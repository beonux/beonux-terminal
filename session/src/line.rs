// SPDX-License-Identifier: MIT OR Apache-2.0
//! The line between the terminal and the program.

use std::ffi::{OsStr, OsString};
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Error, ErrorKind, Result};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use crate::files::{usual_limit, VARIABLE};
use rustix::process::{kill_process_group, Pid, Signal};
use rustix::pty::{grantpt, openpt, ptsname, unlockpt, OpenptFlags};
use rustix::termios::{tcgetpgrp, tcsetwinsize, Winsize};

/// How large the terminal is, as programs ask for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    /// Rows of text.
    pub rows: u16,
    /// Columns of text.
    pub columns: u16,
    /// Pixels from left to right, or 0.
    pub width: u16,
    /// Pixels from top to bottom, or 0.
    pub height: u16,
}

/// Our end of the line. Read what the program writes, and write what is typed.
#[derive(Debug)]
pub struct Line {
    ours: File,
}

impl Line {
    /// Starts a program at the other end of a new line. `starter` is the path of
    /// `beonux-terminal-start`, which makes the line the terminal of the program.
    pub fn start(starter: &Path, command: &Command, size: Size) -> Result<(Self, Child)> {
        find(command)?;
        let ours = open()?;
        let (line, theirs) = Self::connected(ours, size)?;
        let mut started = through(starter, command);
        started
            .stdin(theirs.try_clone()?)
            .stdout(theirs.try_clone()?)
            .stderr(theirs);
        started.spawn().map(|child| (line, child))
    }

    /// The line of which this is our end, and its other end. It fails for all but the first end of a
    /// terminal line, such as `/dev/ptmx` gives it.
    pub fn connected(ours: OwnedFd, size: Size) -> Result<(Self, File)> {
        let line = Self { ours: ours.into() };
        line.resize(size)?;
        let ready = grantpt(&line.ours).and_then(|()| unlockpt(&line.ours));
        let name = ready.and_then(|()| ptsname(&line.ours, Vec::new()))?;
        let name = OsStr::from_bytes(name.as_bytes());
        let flags = OpenptFlags::NOCTTY.bits() as i32;
        let theirs = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(flags)
            .open(name);
        theirs.map(|theirs| (line, theirs))
    }

    /// Tells the program the new size.
    pub fn resize(&self, size: Size) -> Result<()> {
        let Size {
            rows,
            columns,
            width,
            height,
        } = size;
        let size = Winsize {
            ws_row: rows,
            ws_col: columns,
            ws_xpixel: width,
            ws_ypixel: height,
        };
        tcsetwinsize(&self.ours, size).map_err(Error::from)
    }

    /// A second handle of the same line, so that one thread reads while another writes.
    pub fn try_clone(&self) -> Result<Self> {
        self.ours.try_clone().map(|ours| Self { ours })
    }

    /// Tells the program that was started, and the one in front, that their terminal is gone, as
    /// when a window is closed.
    ///
    /// Closing our end does the same, but only once no thread reads it any more.
    pub fn hang_up(&self, process: &Child) {
        let front = tcgetpgrp(&self.ours).ok();
        // The program leads a group of its own since it was started.
        for group in [front, Some(Pid::from_child(process))]
            .into_iter()
            .flatten()
        {
            // It fails when the program has ended.
            let _ = kill_process_group(group, Signal::HUP);
        }
    }
}

/// Our end of a new line, which no program inherits.
#[cfg(target_os = "linux")]
fn open() -> rustix::io::Result<OwnedFd> {
    openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)
}

/// The same where it takes two steps.
#[cfg(not(target_os = "linux"))]
fn open() -> rustix::io::Result<OwnedFd> {
    let ours = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
    rustix::io::fcntl_setfd(&ours, rustix::io::FdFlags::CLOEXEC)?;
    Ok(ours)
}

/// The starter with this program as its words, in the same folder and environment.
fn through(starter: &Path, command: &Command) -> Command {
    let mut started = Command::new(starter);
    started.arg(command.get_program()).args(command.get_args());
    for (name, value) in command.get_envs() {
        match value {
            Some(value) => started.env(name, value),
            None => started.env_remove(name),
        };
    }
    usual_limit().map(|usual| started.env(VARIABLE, usual.to_string()));
    command
        .get_current_dir()
        .map(|folder| started.current_dir(folder));
    started
}

/// Where the program of this order could be.
fn places(command: &Command) -> Vec<PathBuf> {
    let program = Path::new(command.get_program());
    if program.components().count() != 1 {
        return vec![program.to_owned()];
    }
    let set = command
        .get_envs()
        .find(|(name, _)| *name == "PATH")
        .map(|(_, path)| path);
    let folders: OsString = match set {
        Some(path) => path.unwrap_or_default().to_owned(),
        None => std::env::var_os("PATH").unwrap_or_default(),
    };
    let folders = std::env::split_paths(&folders);
    folders.map(|folder| folder.join(program)).collect()
}

/// An error if there is no such program, or if it may not run, so that the window can say it.
fn find(command: &Command) -> Result<()> {
    let places = places(command).into_iter();
    let files: Vec<_> = places
        .filter_map(|place| place.metadata().ok().filter(Metadata::is_file))
        .collect();
    if files.is_empty() {
        return Err(ErrorKind::NotFound.into());
    }
    let may_run = |file: &Metadata| file.permissions().mode() & 0o111 != 0;
    files
        .iter()
        .any(may_run)
        .then_some(())
        .ok_or_else(|| ErrorKind::PermissionDenied.into())
}

impl io::Read for Line {
    /// Reads what the program has written. 0 bytes mean that it has ended.
    fn read(&mut self, bytes: &mut [u8]) -> Result<usize> {
        match self.ours.read(bytes) {
            // Linux reports the end of the program as an error.
            Err(error) if error.raw_os_error() == Some(rustix::io::Errno::IO.raw_os_error()) => {
                Ok(0)
            }
            result => result,
        }
    }
}

impl io::Write for Line {
    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        self.ours.write(bytes)
    }

    fn flush(&mut self) -> Result<()> {
        self.ours.flush()
    }
}
