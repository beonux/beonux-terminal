// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a person does in a shell every day, with the bytes that the keys of the window send.
//!
//! `SHELL_HOME=FOLDER` takes the shell files from a copy of a home folder in the place of none.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod support;

use beonux_terminal::block::Stage;
use beonux_terminal::keys::{self, held, Key};
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use support::Session;

/// zsh knows neither Home nor End without a file. This is how its handbook binds them.
const KEYS: &str = "bindkey -e
zmodload zsh/terminfo
zle-line-init() { echoti smkx }
zle-line-finish() { echoti rmkx }
zle -N zle-line-init
zle -N zle-line-finish
bindkey \"$terminfo[khome]\" beginning-of-line
bindkey \"$terminfo[kend]\" end-of-line
bindkey \"$terminfo[kdch1]\" delete-char
";

/// A person at the keyboard.
struct Person(Session);

impl Person {
    fn at(name: &str, program: &str) -> Self {
        let home = std::env::var_os("SHELL_HOME");
        let session = home.map_or_else(
            || Session::start(name, program, &[(".zshrc", KEYS)]),
            |home| Session::start_in(name, program, Path::new(&home)),
        );
        let mut person = Self(session);
        person.wait_for_prompt();
        person
    }

    fn wait_for_prompt(&mut self) {
        self.0.wait("prompt", |terminal| {
            let last = terminal.blocks().last();
            last.is_some_and(|block| block.stage == Stage::Asking)
        });
        // Some draw their prompt a second time when all its parts are known.
        self.0.listen(250);
    }

    fn press(&mut self, key: Key, holding: u8) {
        let terminal = &self.0.terminal;
        let bytes = keys::bytes(key, holding, terminal.modes(), terminal.is_alternate());
        self.0.line.write_all(&bytes).unwrap();
        // A person is slower than this, and completions need a moment.
        self.0.listen(40);
    }

    fn write(&mut self, text: &str) {
        for character in text.chars() {
            self.press(Key::Character(character), 0);
        }
    }

    fn control(&mut self, letter: char) {
        self.press(Key::Character(letter), held::CONTROL);
    }

    /// The number of the last command that has ended. A prompt that is drawn anew counts too, so
    /// numbers may be left out.
    fn last_ended(&self) -> u32 {
        let blocks = self.0.terminal.blocks();
        let has_ended = |number: &u32| {
            let block = blocks.numbered(*number);
            block.is_some_and(|block| matches!(block.stage, Stage::Ended { .. }))
        };
        let last = blocks.last().map_or(0, |block| block.number);
        (1..=last).rev().find(has_ended).unwrap_or_default()
    }

    /// Waits for the end of a command after this one, and says what it wrote.
    fn output_after(&mut self, number: u32) -> String {
        let end = std::time::Instant::now() + support::PATIENCE;
        while self.last_ended() == number {
            assert!(
                std::time::Instant::now() < end,
                "no end:\n{}",
                self.0.text()
            );
            self.0.listen(20);
        }
        self.wait_for_prompt();
        self.0
            .terminal
            .output(self.last_ended())
            .unwrap_or_default()
    }

    /// Presses Enter, and waits for the result.
    fn enter(&mut self) -> String {
        let number = self.last_ended();
        self.press(Key::Enter, 0);
        self.output_after(number)
    }

    /// Starts a command that does not end by itself.
    fn starts(&mut self, text: &str) {
        self.write(text);
        self.press(Key::Enter, 0);
        self.0.wait("start of the command", |terminal| {
            let last = terminal.blocks().last();
            last.is_some_and(|block| matches!(block.stage, Stage::Running(_)))
        });
        self.0.listen(500);
    }

    fn exit(&self) -> Option<i32> {
        Session::exit(self.0.terminal.blocks().numbered(self.last_ended())?)
    }

    fn says(&mut self, text: &str) -> String {
        self.write(text);
        self.enter()
    }
}

fn writes_and_corrects(person: &mut Person) {
    assert_eq!(person.says("echo 'é 日本 🙂'"), "é 日本 🙂");
    person.write("echo ac");
    person.press(Key::Left, 0);
    person.write("b");
    person.press(Key::Home, 0);
    person.press(Key::End, 0);
    person.write("dx");
    person.press(Key::Backspace, 0);
    assert_eq!(person.enter(), "abcd", "{}", person.0.text());
    assert_eq!(person.says("sh -c 'exit 7'"), "");
    assert_eq!(person.exit(), Some(7));
}

fn completes_a_name(person: &mut Person) {
    std::fs::write(person.0.home.join("longname.txt"), "found it\n").unwrap();
    person.write("cat longn");
    person.press(Key::Tab, 0);
    person.0.listen(700);
    // Some have another program behind `cat`, with a frame around the text.
    assert!(person.enter().contains("found it"), "{}", person.0.text());
}

fn finds_older_commands(person: &mut Person) {
    assert_eq!(person.says("echo first"), "first");
    assert_eq!(person.says("echo second"), "second");
    // Some open a list with the first one, which takes a moment.
    person.press(Key::Up, 0);
    person.0.listen(400);
    person.press(Key::Up, 0);
    person.0.listen(200);
    assert_eq!(person.enter(), "first");
    person.control('r');
    person.0.listen(400);
    person.write("o sec");
    person.0.listen(400);
    let number = person.last_ended();
    person.press(Key::Enter, 0);
    person.0.listen(500);
    // In some shells the first Enter only takes the command over.
    if person.last_ended() == number {
        person.press(Key::Enter, 0);
    }
    assert_eq!(person.output_after(number), "second");
}

fn stops_and_goes_on(person: &mut Person) {
    person.write("echo not this");
    person.control('c');
    person.wait_for_prompt();
    assert_eq!(person.says("echo this"), "this");
    person.starts("sleep 60");
    person.control('z');
    person.wait_for_prompt();
    assert!(person.says("jobs").contains("sleep"), "{}", person.0.text());
    person.starts("fg");
    let number = person.last_ended();
    person.control('c');
    person.output_after(number);
    // fish forgets the result of what came back with fg, so this one starts in front.
    person.starts("sleep 60");
    let number = person.last_ended();
    person.control('c');
    person.output_after(number);
    assert_eq!(person.exit(), Some(130));
}

/// A program that is killed cannot put the line back as it was.
fn stays_whole_after_an_untidy_program(person: &mut Person) {
    // By another name, as a person who writes `stty` themselves wants to change the line.
    person.says("cp \"$(command -v stty)\" ./untidy");
    person.says("sh -c './untidy raw -echo; exit 137'");
    assert_eq!(person.exit(), Some(137));
    assert_eq!(person.says("printf 'one\\ntwo\\n'"), "one\ntwo");
}

fn pastes_two_lines(person: &mut Person) {
    let bytes = keys::pasted("echo one\necho two", person.0.terminal.modes());
    let number = person.last_ended();
    person.0.line.write_all(&bytes).unwrap();
    person.0.listen(400);
    // Nothing runs before the person presses Enter.
    assert_eq!(person.last_ended(), number, "{}", person.0.text());
    person.press(Key::Enter, 0);
    person.output_after(number);
    let text = person.0.text();
    let (one, two) = (text.find("\none\n"), text.find("\ntwo\n"));
    assert!(one.is_some() && one < two, "{text}");
}

fn changes_the_window(person: &mut Person) {
    person.write("echo 'a command that is longer than half of the window is wide'");
    for (rows, columns) in [(24, 40), (12, 60), (30, 100), (24, 80)] {
        person.0.resize(rows, columns);
        person.0.listen(300);
    }
    let told = "a command that is longer than half of the window is wide";
    assert_eq!(person.enter(), told, "{}", person.0.text());
}

fn opens_a_whole_window(person: &mut Person) {
    person.write("less longname.txt");
    person.press(Key::Enter, 0);
    person.0.wait("less", |terminal| {
        let screen = terminal.screen();
        let mut lines = screen.numbers().filter_map(|number| screen.line(number));
        terminal.is_alternate() && lines.any(|line| &*line.text == "found it")
    });
    person.write("q");
    person.wait_for_prompt();
    assert!(!person.0.terminal.is_alternate());
    assert_eq!(person.says("echo back"), "back");
}

fn clears_and_leaves(person: &mut Person) {
    person.control('l');
    person.0.listen(300);
    let screen = person.0.terminal.screen();
    // The cursor is in the first rows, as a prompt may have more than one.
    assert!(screen.cursor().row < 4, "{}", person.0.text());
    assert_eq!(person.says("echo clean"), "clean");
    person.control('d');
    let ended = (0..200).any(|_| {
        person.0.listen(20);
        std::thread::sleep(Duration::from_millis(5));
        matches!(person.0.child.try_wait(), Ok(Some(_)))
    });
    assert!(ended, "{}", person.0.text());
}

/// A part of the day.
type Act = fn(&mut Person);

fn a_day(name: &str, program: &str) {
    let mut person = Person::at(name, program);
    let acts: [(&str, Act); 9] = [
        ("writes and corrects", writes_and_corrects),
        ("completes a name", completes_a_name),
        ("finds older commands", finds_older_commands),
        ("stops and goes on", stops_and_goes_on),
        ("stays whole", stays_whole_after_an_untidy_program),
        ("pastes two lines", pastes_two_lines),
        ("changes the window", changes_the_window),
        ("opens a whole window", opens_a_whole_window),
        ("clears and leaves", clears_and_leaves),
    ];
    for (what, act) in acts {
        println!("{name} {what}");
        act(&mut person);
    }
}

#[test]
fn a_day_in_zsh_goes_well() {
    a_day("day-zsh", "/usr/bin/zsh");
}

#[test]
fn a_day_in_bash_goes_well() {
    a_day("day-bash", "/usr/bin/bash");
}

#[test]
fn a_day_in_fish_goes_well() {
    a_day("day-fish", "/usr/bin/fish");
}
