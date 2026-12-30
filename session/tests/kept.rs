// SPDX-License-Identifier: MIT OR Apache-2.0
//! Our files for the shells, on a computer on which no package has put them.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal_session::shell::put_files;
use std::fs;
use std::path::{Path, PathBuf};

const NAMES: [&str; 2] = ["bashrc", "zsh/.zshenv"];

fn new_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("beonux-kept-{name}-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    folder
}

fn assert_whole(folder: &Path) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("shell");
    for name in NAMES {
        let (kept, own) = (folder.join(name), source.join(name));
        assert_eq!(fs::read(kept).unwrap(), fs::read(own).unwrap(), "{name}");
    }
    assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
    assert_eq!(fs::read_dir(folder.join("zsh")).unwrap().count(), 1);
}

#[test]
fn the_files_are_put_once_and_replaced_when_they_differ() {
    let folder = new_folder("put");
    put_files(&folder).unwrap();
    assert_whole(&folder);
    let written = || fs::metadata(folder.join("bashrc")).unwrap().modified();
    let before = written().unwrap();
    put_files(&folder).unwrap();
    assert_eq!(written().unwrap(), before);
    fs::write(folder.join("bashrc"), "of an older version").unwrap();
    put_files(&folder).unwrap();
    assert_whole(&folder);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_folder_that_cannot_be_written_is_an_error() {
    let folder = new_folder("blocked");
    // A file stands where the folder should be.
    fs::write(folder.join("file"), "").unwrap();
    assert!(put_files(&folder.join("file")).is_err());
    // A folder stands where a file should be.
    fs::create_dir_all(folder.join("taken/bashrc/in")).unwrap();
    assert!(put_files(&folder.join("taken")).is_err());
    // A folder stands where the new file is written first.
    let fresh = format!("fresh/bashrc.{}", std::process::id());
    fs::create_dir_all(folder.join(fresh)).unwrap();
    assert!(put_files(&folder.join("fresh")).is_err());
    fs::remove_dir_all(folder).unwrap();
}
