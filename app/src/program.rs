// SPDX-License-Identifier: MIT OR Apache-2.0
//! The program: one process for all windows, so that the second one opens at once.

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;
use std::rc::{Rc, Weak};

use beonux_terminal::settings::{Look, Settings};
use beonux_terminal_session::files::{check_window, raise_limit};
use beonux_terminal_session::shell;
use gtk::prelude::*;
use gtk::{gio, glib};

use crate::choices;
use crate::notices;
use crate::options::{self, Options, APP};
use crate::theme::{self, Palette};
use crate::window::{Window, STYLE};

/// Every shortcut: what it does, its keys, and how the menu shows them.
///
/// In Beonux, Super and a letter reaches a terminal as Control, Shift and that letter, because
/// Control and a letter belongs to the programs in it.
pub const SHORTCUTS: [(&str, &[&str], &str); 30] = [
    ("win.new-tab", &["<Ctrl><Shift>t"], "Super T"),
    ("app.new-window", &["<Ctrl><Shift>n"], "Super N"),
    ("win.close-tab", &["<Ctrl><Shift>w"], "Super W"),
    ("win.find", &["<Ctrl><Shift>f"], "Super F"),
    ("win.shell-beside", &["<Ctrl><Shift>o"], "Ctrl Shift O"),
    ("win.shell-below", &["<Ctrl><Shift>e"], "Ctrl Shift E"),
    ("win.one-or-all", &["<Ctrl><Shift>m"], "Ctrl Shift M"),
    ("win.go-left", &["<Ctrl><Alt>Left"], "Ctrl Alt ←"),
    ("win.go-right", &["<Ctrl><Alt>Right"], "Ctrl Alt →"),
    ("win.go-up", &["<Ctrl><Alt>Up"], "Ctrl Alt ↑"),
    ("win.go-down", &["<Ctrl><Alt>Down"], "Ctrl Alt ↓"),
    (
        "win.border-left",
        &["<Ctrl><Alt><Shift>Left"],
        "Ctrl Alt Shift ←",
    ),
    (
        "win.border-right",
        &["<Ctrl><Alt><Shift>Right"],
        "Ctrl Alt Shift →",
    ),
    (
        "win.border-up",
        &["<Ctrl><Alt><Shift>Up"],
        "Ctrl Alt Shift ↑",
    ),
    (
        "win.border-down",
        &["<Ctrl><Alt><Shift>Down"],
        "Ctrl Alt Shift ↓",
    ),
    ("win.copy", &["<Ctrl><Shift>c"], "Super C"),
    ("win.paste", &["<Ctrl><Shift>v", "<Shift>Insert"], "Super V"),
    (
        "win.larger",
        &[
            "<Ctrl><Shift>plus",
            "<Ctrl><Shift>equal",
            "<Ctrl>plus",
            "<Ctrl>equal",
            "<Ctrl>KP_Add",
        ],
        "Super +",
    ),
    (
        "win.smaller",
        &[
            "<Ctrl><Shift>minus",
            "<Ctrl><Shift>underscore",
            "<Ctrl>minus",
            "<Ctrl>KP_Subtract",
        ],
        "Super −",
    ),
    // The key of 0 gives à on a French keyboard, unless Shift is held.
    (
        "win.usual-size",
        &["<Ctrl><Shift>0", "<Ctrl>0", "<Ctrl>agrave", "<Ctrl>KP_0"],
        "Ctrl 0",
    ),
    (
        "win.next-tab",
        &["<Ctrl>Tab", "<Ctrl>Page_Down"],
        "Ctrl Tab",
    ),
    (
        "win.previous-tab",
        &["<Ctrl><Shift>Tab", "<Ctrl>Page_Up"],
        "Ctrl Shift Tab",
    ),
    ("win.block-above", &["<Ctrl><Shift>Up"], "Ctrl Shift ↑"),
    ("win.block-below", &["<Ctrl><Shift>Down"], "Ctrl Shift ↓"),
    (
        "win.block-menu",
        &["<Ctrl><Shift>Return", "Menu"],
        "Ctrl Shift Enter",
    ),
    ("win.run-again", &["<Ctrl><Shift>r"], "Ctrl Shift R"),
    ("win.window-up", &["<Shift>Page_Up"], "Shift Page Up"),
    ("win.window-down", &["<Shift>Page_Down"], "Shift Page Down"),
    ("win.end", &["<Shift>End"], "Shift End"),
    ("win.copy-command", &[], ""),
];

/// Where a package puts the files for the shells, seen from its prefix, such as `/usr`.
const SHELLS: &str = "share/beonux-terminal/shell";

/// Where a package puts the program that starts the shell.
const STARTER: &str = "lib/beonux-terminal/beonux-terminal-start";

/// What all windows share.
#[derive(Debug)]
pub struct Program {
    /// The colours now.
    pub palette: Cell<Palette>,
    /// Whether the window needs buttons of its own. In Beonux the desktop has them.
    pub has_buttons: bool,
    /// What the person has chosen.
    pub settings: RefCell<Settings>,
    files: PathBuf,
    windows: RefCell<Vec<Weak<Window>>>,
}

impl Program {
    /// What windows share, before there are any.
    #[must_use]
    pub fn new(has_buttons: bool, files: PathBuf) -> Rc<Self> {
        Rc::new(Self {
            palette: Cell::new(theme::palette(true)),
            settings: RefCell::default(),
            has_buttons,
            files,
            windows: RefCell::default(),
        })
    }

    /// The shell of the person, in this folder or in the home folder.
    #[must_use]
    pub fn shell(&self, folder: Option<PathBuf>) -> Command {
        let own = std::env::var_os("ZDOTDIR");
        let mut command = shell::command(
            &shell::usual(std::env::var_os("SHELL")),
            &self.files,
            own.as_deref(),
        );
        prepare(&mut command, folder);
        command
    }

    fn command(&self, options: Options, folder: Option<PathBuf>) -> Command {
        let folder = options.folder.or(folder);
        let mut words = options.program.into_iter();
        let Some(program) = words.next() else {
            return self.shell(folder);
        };
        let mut command = Command::new(program);
        command.args(words);
        prepare(&mut command, folder);
        command
    }

    /// Opens a window with this program.
    pub fn open(self: &Rc<Self>, app: &gtk::Application, command: Command) -> Option<Rc<Window>> {
        self.windows
            .borrow_mut()
            .retain(|window| window.strong_count() > 0);
        let others = self.windows.borrow().len();
        if let Err(error) = check_window(others) {
            eprintln!("beonux-terminal: no room for a window: {error}");
            return None;
        }
        let window = Window::new(app, self, command);
        self.windows.borrow_mut().push(Rc::downgrade(&window));
        Some(window)
    }

    /// Takes the theme of the desktop, unless the person has chosen one.
    fn change(&self, is_dark: bool) {
        let is_dark = match self.settings.borrow().look {
            Look::System => is_dark,
            look => look == Look::Dark,
        };
        self.palette.set(theme::palette(is_dark));
        for window in self.windows.borrow().iter().filter_map(Weak::upgrade) {
            window.renew_colours();
        }
    }

    /// Takes other settings for all windows, and for the lines above the screen for new tabs.
    fn take(&self, settings: Settings) {
        let old = self.settings.replace(settings);
        if old.look != self.settings.borrow().look {
            self.change(theme::is_dark(theme::setting().as_ref()));
        }
        for window in self.windows.borrow().iter().filter_map(Weak::upgrade) {
            window.renew_letters();
        }
    }

    /// Reads the file with settings now and after each change.
    fn follow_choices(self: &Rc<Self>) {
        let place = choices::place();
        self.settings.replace(choices::read(&place));
        let own = Rc::clone(self);
        let monitor = choices::follow(place, move |settings| own.take(settings));
        // It is needed for the whole run.
        std::mem::forget(monitor);
    }

    /// Colours, shortcuts and what the app can do. Call it once, when GTK has started.
    pub fn begin(self: &Rc<Self>, app: &gtk::Application) {
        beonux_look::style::install(STYLE);
        self.follow_choices();
        let settings = theme::setting();
        self.change(theme::is_dark(settings.as_ref()));
        if let Some(settings) = settings {
            let own = Rc::clone(self);
            theme::follow(&settings, move |is_dark| own.change(is_dark));
            // The signal lasts as long as the object, so keep it for the whole run.
            std::mem::forget(settings);
        }
        for (action, keys, _) in SHORTCUTS {
            app.set_accels_for_action(action, keys);
        }
        let action = gio::SimpleAction::new("new-window", None);
        let (own, weak) = (Rc::clone(self), app.downgrade());
        action.connect_activate(move |_, _| {
            if let Some(app) = weak.upgrade() {
                own.open(&app, own.shell(None));
            }
        });
        app.add_action(&action);
        let own = Rc::clone(self);
        app.add_action(&notices::action(move |tab| {
            let windows = own.windows.borrow().clone();
            let windows = windows.iter().filter_map(Weak::upgrade);
            windows.for_each(|window| window.go_to(tab));
        }));
    }
}

fn prepare(command: &mut Command, folder: Option<PathBuf>) {
    shell::introduce(command);
    let folder = folder
        .filter(|folder| folder.is_dir())
        .unwrap_or_else(glib::home_dir);
    command.current_dir(folder);
}

/// The same prefix as this program has in its folder `bin`, and this part of it.
fn beside_bin(part: &str) -> Option<PathBuf> {
    let here = std::env::current_exe().ok()?;
    let bin = here.parent().filter(|folder| folder.ends_with("bin"))?;
    Some(bin.parent()?.join(part))
}

/// The files for the shells: those of a package if this program is a part of it, or else our own
/// copy in the data folder of the person, as after a build or `cargo install`.
fn files() -> PathBuf {
    if let Some(installed) = beside_bin(SHELLS).filter(|folder| folder.is_dir()) {
        return installed;
    }
    let kept = glib::user_data_dir().join("beonux-terminal/shell");
    if let Err(error) = shell::put_files(&kept) {
        eprintln!("beonux-terminal: no blocks, {}: {error}", kept.display());
    }
    kept
}

/// The program that takes the terminal line and becomes the shell: beside this one after a build,
/// and in a folder of its own on a computer where it is installed.
#[must_use]
pub fn starter() -> PathBuf {
    let here = std::env::current_exe().unwrap_or_default();
    // Tests lie some folders deeper.
    let depth = if cfg!(debug_assertions) { 6 } else { 1 };
    let folders = here.ancestors().skip(1).take(depth);
    let mut beside = folders.map(|folder| folder.join("beonux-terminal-start"));
    beside
        .find(|path| path.is_file())
        .or_else(|| beside_bin(STARTER))
        .unwrap_or_default()
}

/// Runs the program with the words of the command line.
#[must_use]
pub fn run(words: Vec<OsString>) -> glib::ExitCode {
    let options = match options::read(words.iter().skip(1).cloned()) {
        Ok(options) => options,
        Err(word) => {
            eprint!("beonux-terminal: what is {word}?\n\n{}", options::HELP);
            return glib::ExitCode::from(2);
        }
    };
    if let Some(text) = options.says {
        print!("{text}");
        return glib::ExitCode::SUCCESS;
    }
    raise_limit();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let program = Program::new(!desktop.to_lowercase().contains("beonux"), files());
    let app = gtk::Application::builder()
        .application_id(options.class.as_deref().unwrap_or(APP))
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let own = Rc::clone(&program);
    app.connect_startup(move |app| own.begin(app));
    app.connect_command_line(move |app, line| {
        let Ok(options) = options::read(line.arguments().into_iter().skip(1)) else {
            return glib::ExitCode::from(2);
        };
        let is_held = options.is_held;
        let Some(window) = program.open(app, program.command(options, line.cwd())) else {
            return glib::ExitCode::FAILURE;
        };
        if is_held {
            window.tab().inspect(|tab| tab.view().hold());
        }
        glib::ExitCode::SUCCESS
    });
    app.run_with_args_os(&words)
}
