// SPDX-License-Identifier: GPL-3.0-or-later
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

use crate::again;
use crate::choices;
use crate::graphics;
use crate::keeper::{Keeper, SOON};
use crate::notices;
use crate::options::{self, Options, APP};
use crate::portal;
use crate::start::Start;
use crate::texts::say;
use crate::theme::{self, Palette};
use crate::view::View;
use crate::window::{Window, STYLE};

/// Every shortcut: what it does, its keys, and how the menu shows them.
///
/// In Beonux, Super and a letter reaches a terminal as Control, Shift and that letter, because
/// Control and a letter belongs to the programs in it.
pub const SHORTCUTS: [(&str, &[&str], &str); 36] = [
    ("win.new-tab", &["<Ctrl><Shift>t"], "Super T"),
    ("app.new-window", &["<Ctrl><Shift>n"], "Super N"),
    ("win.close-tab", &["<Ctrl><Shift>w"], "Super W"),
    ("win.find", &["<Ctrl><Shift>f"], "Super F"),
    ("win.list", &["<Ctrl><Shift>b"], "Ctrl Shift B"),
    ("win.rename", &["<Ctrl><Shift>F2"], "Ctrl Shift F2"),
    // F1 alone and Ctrl Q belong to the programs in the terminal.
    ("win.guide", &["<Ctrl><Shift>F1"], "Ctrl Shift F1"),
    ("app.quit", &["<Ctrl><Shift>q"], "Ctrl Shift Q"),
    (
        "win.session-up",
        &["<Ctrl><Shift>Page_Up"],
        "Ctrl Shift Page Up",
    ),
    (
        "win.session-down",
        &["<Ctrl><Shift>Page_Down"],
        "Ctrl Shift Page Down",
    ),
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
    /// What remembers the windows.
    pub keeper: Keeper,
    /// The last failure that was told, and the window that tells it.
    failure: RefCell<(String, glib::WeakRef<gtk::Window>)>,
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
            keeper: Keeper::default(),
            failure: RefCell::default(),
            files,
            windows: RefCell::default(),
        })
    }

    /// Whether a window tells this failure right now.
    pub(crate) fn tells(&self, error: &str) -> bool {
        let failure = self.failure.borrow();
        failure.0 == error
            && failure
                .1
                .upgrade()
                .is_some_and(|window| window.is_visible())
    }

    /// This window tells this failure.
    pub(crate) fn note_failure(&self, error: &str, window: &gtk::Window) {
        *self.failure.borrow_mut() = (error.to_owned(), window.downgrade());
    }

    /// The shell of the person, in this folder or in the home folder.
    #[must_use]
    pub fn shell(&self, folder: Option<PathBuf>) -> Start {
        let own = std::env::var_os("ZDOTDIR");
        let mut command = shell::command(
            &shell::usual(std::env::var_os("SHELL")),
            &self.files,
            own.as_deref(),
        );
        prepare(&mut command, folder);
        Start::shell(command)
    }

    /// A shell in the place of a program that could not start. Where that was the shell of the
    /// person, it is the one that every system has.
    pub(crate) fn other_shell(&self, view: &View) -> Start {
        let folder = view.first_folder();
        if !view.is_shell() {
            return self.shell(folder);
        }
        let mut command = shell::command(&shell::usual(None), &self.files, None);
        prepare(&mut command, folder);
        Start::shell(command)
    }

    fn start(&self, options: Options, folder: Option<PathBuf>) -> Start {
        let folder = options.folder.or(folder);
        let mut words = options.program.into_iter();
        let Some(program) = words.next() else {
            return self.shell(folder);
        };
        let mut command = Command::new(program);
        command.args(words);
        prepare(&mut command, folder);
        Start::program(command)
    }

    /// Opens a window with this program.
    pub fn open(self: &Rc<Self>, app: &gtk::Application, start: Start) -> Option<Rc<Window>> {
        self.add(|| Window::new(app, self, start))
    }

    /// Opens a window, if there is room for one.
    fn add(&self, open: impl FnOnce() -> Rc<Window>) -> Option<Rc<Window>> {
        self.windows
            .borrow_mut()
            .retain(|window| window.strong_count() > 0);
        let others = self.windows.borrow().len();
        if let Err(error) = check_window(others) {
            eprintln!("beonux-terminal: no room for a window: {error}");
            return None;
        }
        let window = open();
        self.windows.borrow_mut().push(Rc::downgrade(&window));
        Some(window)
    }

    /// Does what a call of the program asks for, also one from another process.
    fn answer(
        self: &Rc<Self>,
        app: &gtk::Application,
        line: &gio::ApplicationCommandLine,
    ) -> glib::ExitCode {
        let Ok(options) = options::read(line.arguments().into_iter().skip(1)) else {
            return glib::ExitCode::from(2);
        };
        let is_plain = options.program.is_empty() && options.folder.is_none();
        let is_first = !self.keeper.is_on();
        if is_first && self.bring_back(app, kept_at(app)) && is_plain {
            return glib::ExitCode::SUCCESS;
        }
        let is_held = options.is_held;
        let Some(window) = self.open(app, self.start(options, line.cwd())) else {
            // The code 1 would say that nobody has heard the call.
            return glib::ExitCode::from(3);
        };
        if is_held {
            window.tab().inspect(|tab| tab.view().hold());
        }
        glib::ExitCode::SUCCESS
    }

    /// Brings the windows back that were open when the terminal was cut off, and remembers all
    /// windows at this place from now on. Says whether one came back.
    pub fn bring_back(self: &Rc<Self>, app: &gtk::Application, place: PathBuf) -> bool {
        let kept = self.keeper.begin(place);
        let opened = kept
            .iter()
            .filter_map(|window| self.add(|| Window::again(app, self, window)));
        opened.count() > 0
    }

    /// Writes down in a moment which windows there are.
    pub fn keep_soon(self: &Rc<Self>) {
        if !self.keeper.is_on() || self.keeper.is_waiting.replace(true) {
            return;
        }
        let wait = self.keeper.rest() + SOON;
        let own = Rc::clone(self);
        glib::timeout_add_local_once(wait, move || own.keep());
    }

    /// Writes down now which windows there are.
    pub fn keep(&self) {
        self.keeper.is_waiting.set(false);
        let windows = self.windows.borrow();
        let windows = windows.iter().filter_map(Weak::upgrade);
        let kept: Vec<_> = windows.filter_map(|window| window.kept()).collect();
        self.keeper.keep(&kept);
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

    /// The letters of the shells grow with the text size of the desktop.
    fn follow_text_size(self: &Rc<Self>) {
        let own = Rc::downgrade(self);
        let change = move |_: &gtk::Settings| {
            let program = own.upgrade();
            let windows = program.map(|program| program.windows.borrow().clone());
            for window in windows.iter().flatten().filter_map(Weak::upgrade) {
                window.show_letters();
            }
        };
        if let Some(settings) = gtk::Settings::default() {
            settings.connect_gtk_xft_dpi_notify(change);
        }
    }

    /// Colours, shortcuts and what the app can do. Call it once, when GTK has started.
    pub fn begin(self: &Rc<Self>, app: &gtk::Application) {
        beonux_look::style::install(STYLE);
        self.follow_choices();
        self.follow_text_size();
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
        let quit = gio::SimpleAction::new("quit", None);
        let own = Rc::clone(self);
        quit.connect_activate(move |_, _| {
            // Each window asks first if a command still runs in it.
            let windows = own.windows.borrow().clone();
            let windows = windows.iter().filter_map(Weak::upgrade);
            windows.for_each(|window| window.window.close());
        });
        app.add_action(&quit);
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
    portal::give_back(command);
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

/// Where the windows are remembered. Each name for the desktop has its own.
fn kept_at(app: &gtk::Application) -> PathBuf {
    let name = app.application_id().unwrap_or_else(|| APP.into());
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from);
    state
        .filter(|state| state.is_absolute())
        .unwrap_or_else(|| glib::home_dir().join(".local/state"))
        .join("beonux-terminal")
        .join(format!("{name}.windows"))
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
    if options.is_preparing {
        graphics::prepare();
        return glib::ExitCode::SUCCESS;
    }
    let name = options.class.as_deref().unwrap_or(APP);
    portal::pass_by(name, &words);
    raise_limit();
    // A question is a window of its own, and the desktop has to know whose it is.
    glib::set_prgname(Some(name));
    // The desktop signs our notices with this name.
    glib::set_application_name(&say("Terminal"));
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let program = Program::new(!desktop.to_lowercase().contains("beonux"), files());
    let make = || {
        let app = gtk::Application::builder()
            .application_id(name)
            .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
            .build();
        let own = Rc::clone(&program);
        app.connect_startup(move |app| own.begin(app));
        let own = Rc::clone(&program);
        app.connect_shutdown(move |_| own.keep());
        let own = Rc::clone(&program);
        app.connect_command_line(move |app, line| own.answer(app, line));
        app
    };
    again::run(make, name, &words)
}
