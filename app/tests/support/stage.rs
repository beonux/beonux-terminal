// SPDX-License-Identifier: MIT OR Apache-2.0
//! A window to try things with.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use beonux_terminal_app::program::Program;
use beonux_terminal_app::start::Start;
use beonux_terminal_app::view::View;
use beonux_terminal_app::window::Window;
use beonux_terminal_session::shell;
use gtk::prelude::*;
use gtk::{gio, glib};

/// No step takes so long.
const LONGEST: Duration = Duration::from_secs(20);

thread_local! {
    /// One for all windows, as in the program.
    static APP: (gtk::Application, Rc<Program>) = {
        let app = gtk::Application::new(None::<&str>, gio::ApplicationFlags::NON_UNIQUE);
        app.register(gio::Cancellable::NONE).unwrap();
        // Other tabs start the shell of the person, which here is bash with an empty home.
        let home = std::env::temp_dir().join(format!("beonux-window-home-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        std::env::set_var("SHELL", "/usr/bin/bash");
        let program = Program::new(false, files());
        program.begin(&app);
        (app, program)
    };
}

fn files() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../session/shell")
}

pub struct Stage {
    pub window: Rc<Window>,
    pub home: PathBuf,
}

impl Stage {
    /// A window whose bash has a home folder of its own.
    pub fn new(name: &str, prompt: &str) -> Self {
        let home =
            std::env::temp_dir().join(format!("beonux-window-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(
            home.join(".bashrc"),
            format!("PS1='{prompt}'\nPROMPT_COMMAND=()\n"),
        )
        .unwrap();
        let mut command = shell::command(Path::new("/usr/bin/bash"), &files(), None);
        shell::introduce(&mut command);
        command.env("HOME", &home).current_dir(&home);
        let window = APP
            .with(|(app, program)| program.open(app, Start::shell(command)))
            .expect("room for a window");
        let stage = Self { window, home };
        // The shell does not wait for the window, and the window keeps the size it was started with.
        let early = stage.size();
        assert!(early.is_some(), "no shell before the window");
        stage.wait("prompt", Stage::has_prompt);
        assert_eq!(stage.size(), early);
        stage
    }

    /// Another window, with what this one had.
    pub fn again(&self, kept: &beonux_terminal::places::Window) -> Self {
        let window = APP.with(|(app, program)| Window::again(app, program, kept));
        let home = self.home.clone();
        Self { window, home }
    }

    /// Whether the shell has said something, if only its folder.
    pub fn has_prompt(&self) -> bool {
        let has = self.view().with_terminal(|terminal| {
            let is_named = !terminal.title().is_empty();
            is_named || terminal.folder().is_some()
        });
        has == Some(true)
    }

    /// Rows and columns, once the shell has started.
    fn size(&self) -> Option<(usize, usize)> {
        self.view()
            .with_terminal(|terminal| terminal.screen().size())
    }

    /// The list of sessions, if it is shown.
    pub fn list(&self) -> Option<gtk::Widget> {
        find(self.window.window.upcast_ref(), "list").filter(WidgetExt::is_visible)
    }

    pub fn view(&self) -> View {
        self.window.tab().unwrap().view()
    }

    /// Lets the window work until this is so.
    pub fn wait(&self, what: &str, is_so: impl Fn(&Self) -> bool) {
        let end = Instant::now() + LONGEST;
        while !is_so(self) {
            assert!(Instant::now() < end, "no {what}:\n{}", self.text());
            glib::timeout_add_local_once(Duration::from_millis(5), || {});
            glib::MainContext::default().iteration(true);
        }
    }

    /// Lets the window draw what is new.
    pub fn settle(&self) {
        let end = Instant::now() + Duration::from_millis(200);
        self.wait("picture", |stage| {
            Instant::now() > end && stage.view().is_up_to_date()
        });
    }

    /// Runs a command and waits for the next prompt.
    pub fn run(&self, command: &str) {
        let last = |stage: &Self| {
            let last = |terminal: &beonux_terminal::terminal::Terminal| {
                terminal
                    .blocks()
                    .last()
                    .filter(|block| block.command.is_empty())
                    .map(|block| block.number)
            };
            stage.view().with_terminal(last).flatten()
        };
        self.wait("first prompt", |stage| last(stage).is_some());
        let before = last(self);
        self.view().write(format!("{command}\r").into_bytes());
        self.wait("end of the command", |stage| last(stage) > before);
    }

    pub fn text(&self) -> String {
        let text = self.view().with_terminal(|terminal| {
            let screen = terminal.screen();
            let lines = screen.numbers().filter_map(|number| screen.line(number));
            lines.map(|line| format!("{}\n", line.text)).collect()
        });
        text.unwrap_or_default()
    }

    /// Saves every open menu, which GTK draws on a surface of its own.
    pub fn shoot_menus(&self, name: &str) {
        self.settle();
        let mut waiting: Vec<gtk::Widget> = vec![self.window.window.clone().upcast()];
        let mut at = 0;
        while let Some(widget) = waiting.pop() {
            let mut child = widget.first_child();
            while let Some(one) = child {
                child = one.next_sibling();
                waiting.push(one);
            }
            if let Some(menu) = widget
                .downcast_ref::<gtk::Popover>()
                .filter(|menu| menu.is_visible())
            {
                at += 1;
                save(menu, &format!("{name}-{at}"));
            }
        }
    }

    /// Saves what the window looks like, if somebody wants to see it.
    pub fn shoot(&self, name: &str) {
        self.settle();
        save(&self.window.window, name);
    }
}

/// The first part of this one with this name in the style sheet.
pub fn find(widget: &gtk::Widget, class: &str) -> Option<gtk::Widget> {
    if widget.has_css_class(class) {
        return Some(widget.clone());
    }
    let mut children = std::iter::successors(widget.first_child(), WidgetExt::next_sibling);
    children.find_map(|child| find(&child, class))
}

/// Saves a picture of this window or menu, if somebody wants to see it.
pub fn save(widget: &(impl IsA<gtk::Widget> + IsA<gtk::Native>), name: &str) {
    let Some(folder) = std::env::var_os("SHOTS") else {
        return;
    };
    let paintable = gtk::WidgetPaintable::new(Some(widget));
    let snapshot = gtk::Snapshot::new();
    let by: f32 = std::env::var("BY").map_or(2.0, |by| by.parse().unwrap());
    snapshot.scale(by, by);
    paintable.snapshot(&snapshot, widget.width().into(), widget.height().into());
    let node = snapshot.to_node().unwrap();
    let texture = widget.renderer().unwrap().render_texture(node, None);
    texture
        .save_to_png(Path::new(&folder).join(format!("{name}.png")))
        .unwrap();
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.window.window.destroy();
        while glib::MainContext::default().iteration(false) {}
        let _ = std::fs::remove_dir_all(&self.home);
    }
}
