<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

<p align="center">
  <img src="https://cloudcdn.pro/beonux-icons/v1/logos/beonux-icons.svg" alt="Beonux b logo" width="128" />
</p>

<h1 align="center">beonux-terminal</h1>

<p align="center">
  The terminal of Beonux: small, quick, and each command a block. In preparation.
</p>

<p align="center">
  <a href="https://github.com/beonux/beonux-terminal/actions"><img src="https://img.shields.io/github/actions/workflow/status/beonux/beonux-terminal/ci.yml?style=for-the-badge&amp;logo=github" alt="Build" height="28" /></a>
  <a href="https://github.com/beonux/beonux-terminal/tree/main"><img src="https://img.shields.io/badge/source-v0.0.1-fc8d62?style=for-the-badge&amp;logo=github" alt="Source v0.0.1" height="28" /></a>
  <a href="DEVELOPMENT.md"><img src="https://img.shields.io/badge/docs-guide-4349C8?style=for-the-badge&amp;labelColor=555555&amp;logo=readthedocs" alt="Docs" height="28" /></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/beonux/beonux-terminal"><img src="https://img.shields.io/ossf-scorecard/github.com/beonux/beonux-terminal?style=for-the-badge&amp;label=OpenSSF%20Scorecard&amp;logo=openssf" alt="OpenSSF Scorecard" height="28" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg?style=for-the-badge" alt="License: GPL-3.0-or-later" height="28" /></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/Rust-1.85-93450a.svg?style=for-the-badge&amp;logo=rust" alt="Rust 1.85 or later" height="28" /></a>
</p>

<p align="center">
  <img src="https://cloudcdn.pro/beonux-shell/v1/images/demo-1200-0.0.1.webp" alt="The Beonux desktop: the launcher and the control centre open, then the colours change from dark to light." width="100%" />
</p>

---

## Contents

**Getting started**

- [Install](#install)
- [Requirements](#requirements)
- [Quick Start](#quick-start)

**The beonux-terminal ecosystem**

- [The beonux-terminal ecosystem](#the-beonux-terminal-ecosystem)

**Reference**

- [Capabilities at a glance](#capabilities-at-a-glance)
- [Ecosystem comparison](#ecosystem-comparison)
- [Benchmarks](#benchmarks)
- [Features](#features)
- [Configuration](#configuration)
- [Examples](#examples)

**Operational**

- [When not to use beonux-terminal](#when-not-to-use-beonux-terminal)
- [Development](#development)
- [Security](#security)
- [Documentation](#documentation)
- [Stability guarantees](#stability-guarantees)
- [License](#license)

---

## Install

[Releases](https://github.com/beonux/beonux-terminal/releases) holds the packages of each version, once there is one. To build it yourself, type this. [The design](docs/DESIGN.md) says what is built and what is not.

```sh
git clone https://github.com/beonux/beonux-terminal.git
cd beonux-terminal
make app
sudo make install
```

`make install` puts two programs on your computer, and the window needs both: `beonux-terminal`, the window, and `beonux-terminal-start`, which starts your shell. If you copy them by hand, keep them in one folder. `sudo make uninstall` takes both away again. With `PREFIX=/usr/local` both go there. `beonux-terminal --help` shows the options, and so does `man beonux-terminal` where there is `man`. Beonux has none.

---

## Requirements

Rust 1.92 or later, Git, and GTK 4.14 or later with its development files, on Linux with Wayland. The engine and the session need no GTK and build with Rust 1.85, the version of Debian Stable.

---

## Quick Start

```sh
cargo build --release --workspace
target/release/beonux-terminal
```

A window opens with your shell. To run a program in the place of the shell:

```sh
target/release/beonux-terminal -e tmux new-session
```

---

## The beonux-terminal ecosystem

Start with the [Beonux website](https://beonux.com/) for a tour of the desktop, or read the [USB guide](https://github.com/beonux/beonux-core/blob/main/docs/LIVE-ISO.md) to try it on your computer.

| Component | Purpose | Use case |
| :--- | :--- | :--- |
| [beonux.github.io](https://github.com/beonux/beonux.github.io) | The website, beonux.com. | Discover |
| [beonux-wiki](https://github.com/beonux/beonux-wiki) | The handbook, from the first start to troubleshooting. | Discover |
| [beonux-typography](https://github.com/beonux/beonux-typography) | How Beonux uses type, as a website in English and French. | Discover |
| [beonux-core](https://github.com/beonux/beonux-core) | The system image, its installer and its image tests. | Install |
| [beonux-mac](https://github.com/beonux/beonux-mac) | A Mac app that puts Beonux beside macOS. In preparation. | Install |
| [beonux-iso](https://github.com/beonux/beonux-iso) | The earlier builder of a live USB key. Archived: beonux-core does this now. | Install |
| [beonux-calamares](https://github.com/beonux/beonux-calamares) | The earlier graphical installer. Archived: beonux-core does this now. | Install |
| [beonux-shell](https://github.com/beonux/beonux-shell) | The top bar, dock, launcher, control centre and lock screen. | Desktop |
| [beonux-makiniri](https://github.com/beonux/beonux-makiniri) | The window manager of Beonux, and a Mac app with the same layout. | Desktop |
| [beonux-settings](https://github.com/beonux/beonux-settings) | System Settings, one app for every setting. | Desktop |
| [beonux-ai](https://github.com/beonux/beonux-ai) | The offline assistant, off until you turn it on. | Desktop |
| [beonux-fonts](https://github.com/beonux/beonux-fonts) | Beonux Sans, its terminal cut, and fonts for other languages. | Desktop |
| [beonux-icons](https://github.com/beonux/beonux-icons) | The icons, for light and dark. | Desktop |
| [beonux-wallpapers](https://github.com/beonux/beonux-wallpapers) | The wallpapers, each for light and dark. | Desktop |
| [beonux-plymouth](https://github.com/beonux/beonux-plymouth) | The picture while the computer starts. | Desktop |
| [beonux-common](https://github.com/beonux/beonux-common) | The code that the Beonux apps share. In preparation. | Apps |
| [beonux-preview](https://github.com/beonux/beonux-preview) | Pictures and PDF files. In preparation. | Apps |
| [beonux-video](https://github.com/beonux/beonux-video) | Video Player. In preparation. | Apps |
| [beonux-music](https://github.com/beonux/beonux-music) | Audio Player. In preparation. | Apps |
| [beonux-terminal](https://github.com/beonux/beonux-terminal) | Terminal, for people who type commands. In preparation. | Apps |
| [beonux-calculator](https://github.com/beonux/beonux-calculator) | Calculator, with exact fractions, units and a list of sums. In preparation. | Apps |
| [beonux-app-store](https://github.com/beonux/beonux-app-store) | Apps: find and get what does a task. In preparation. | Apps |
| [beonux-calendar](https://github.com/beonux/beonux-calendar) | Calendar, kept in one file on the computer. In preparation. | Apps |
| [beonux-clock](https://github.com/beonux/beonux-clock) | Clock: world times, alarms, a stopwatch and timers. In preparation. | Apps |
| [beonux-qr](https://github.com/beonux/beonux-qr) | QR codes, as a Rust library. | System |
| [beonux-passkey](https://github.com/beonux/beonux-passkey) | Passkeys kept on the computer. In preparation. | System |
| [beonux-decisions](https://github.com/beonux/beonux-decisions) | The rules for updates and for going back, with their proofs. | System |
| [beonux-upgrade](https://github.com/beonux/beonux-upgrade) | Updates: look for one, try it, keep it or go back. | Maintenance |
| [beonux-recovery](https://github.com/beonux/beonux-recovery) | Tools that repair a computer that does not start. | Maintenance |
| [beonux-press](https://github.com/beonux/beonux-press) | Pictures, artwork and facts for reviewers. | Project |
| [beonux-inventory](https://github.com/beonux/beonux-inventory) | Search everything that Beonux is made of. | System |
| [beonux-i18n](https://github.com/beonux/beonux-i18n) | The words of every translation, their style rules and one check. | Project |
| [.github](https://github.com/beonux/.github) | The page of the organisation and the rules of the community. | Project |

---

## Capabilities at a glance

| Area | Capability | Status |
| :--- | :--- | :--- |
| Commands | Each command is a block with its output, result and time, in bash, zsh, fish and Nushell. Other shells work without blocks | Tested with real shells |
| Commands | Copy a command, its output or both, or run it again | Tested in a real window |
| Window | Tabs, each new one in the same folder | Tested in a real window |
| Window | A list of the sessions by project, with who needs you at the top | Tested in a real window |
| Window | Several shells in one tab, beside and below each other | Tested in a real window |
| Window | Windows, tabs and folders that come back after a restart or crash | Tested with the real program |
| Window | A search in everything that was written | Tested in a real window |
| Window | Mouse, touch and keyboard | Tested in a real window |
| Window | A file with settings that counts at once: letters, font, lines, theme, notices, kept text | Tested in a real window |
| Window | Light and dark, English and French | Tested in a real window |
| Programs | Full-screen programs such as btm, with the mouse and 24-bit colours | Seen in a test machine |
| Programs | Finished pictures only, for programs that announce them (mode 2026) | Tested without a window |
| Work | At most 5 % of one processor core with eight busy agents or builds; when eight shells write without a pause about 4 %, and about 6 % while you watch one of them | [Measured](docs/BENCHMARKS.md) |
| Programs | Pictures between the text: the way of Kitty and Sixel, also in tmux | Tested in a real window; tmux seen |
| Computers | 64-bit ARM, as in a Raspberry Pi | The code compiles; not tried on a real one |

Pictures that move are not shown.

---

## Ecosystem comparison

| Project | Start here for | What you get | What you need |
| :--- | :---: | :---: | :---: |
| beonux-terminal | Many busy windows in little memory | Tabs, blocks and terminals side by side | GTK 4 |
| Kitty | Many settings and small programs | Tabs and terminals side by side | OpenGL |
| Alacritty | A plain window | One terminal | OpenGL |

See [the comparison](docs/COMPARISON.md) for more projects.

---

## Benchmarks

| Scenario | Result | Environment |
| :--- | ---: | :--- |
| Eight windows, each with a busy agent, in the first seconds | 3.2 % of one core, 21 MB | Ryzen AI 9 HX 370, 1 January 2027 |
| One window with a busy agent, in the first seconds | 3.0 % of one core, 15 MB | The same |
| One window at rest | 0.0 % of one core, 13.6 MB | The same |
| The very first window after installing; without `--prepare-graphics` | 13 MB; 53 MB until it is closed | The same |
| Eight shells that wrote without a pause for 20 minutes | 17.8 MB; 19.3 MB when not started from the desktop | The same |
| Read plain text, engine alone | About 440 MB/s | The same |

Little memory for old lines has a price: real text costs the engine 30 to 55 % more cycles, and scrolling through all lines or a new width takes about twice as long, 8 to 33 milliseconds for 10,000 lines. Memory is what the app has for itself alone. It rises with the lines that a tab keeps, until its history is full: [measured over a long time](docs/BENCHMARKS.md#a-long-time). See [every number, and those of others](docs/BENCHMARKS.md).

---

## Features

### Each command is a block

A command, its output, its result and its time belong together. Choose a block with the keyboard, the mouse or a finger, then copy it or run it again. To mark only a part with a finger, rest on a word and move on.

### Made for programs that never rest

All windows share one budget for drawing. The window that you use comes first, and the others are drawn less often. A tab that you do not see is not drawn at all.

### Little memory

Eight windows are one process. A line of the history takes its text and a few bytes for its colours, and old pages are used again, so the number of lines has an end.

### Text that you can read

A program that writes white on a light page, or dark on dark, still gets a contrast of at least 7 to 1. This holds for the sixteen usual colours behind the text; a colour that a program chooses exactly stays as it is.

### Nothing hidden in a paste

Pasted text loses the signs that could end the paste early. No program can read your clipboard, and only you open a link.

---

## Configuration

The app reads one file, `~/.config/beonux-terminal/settings`, and never writes it. A change counts at once. Everything in it can be left out:

```ini
letters = 13             # pixels at the usual text size, from 8 to 55
font = Beonux Sans Mono  # one in which all letters are equally wide
lines = 10000            # rows above the screen, for new tabs, 100000 at most
theme = system           # or light, or dark
notices = yes            # or no: none on the desktop
keep-text = no           # or yes: the text comes back after a restart
```

A line that makes no sense is named in the journal and changes nothing. These keys work in every window; Super is the same as Ctrl and Shift together for T, N, W, F, C, V, + and −.

| Keys | What they do |
| :--- | :--- |
| Ctrl Shift B | Show or hide the list of sessions |
| Ctrl Shift F1 | The guide, inside the app |
| Ctrl Shift F2 | Rename the session |
| Ctrl Shift Page Up, Page Down | Move the session in the list |
| Ctrl Shift T, N, W | New tab, new window, close the tab |
| Ctrl Shift F | Find |
| Ctrl Shift C, V | Copy, paste |
| Ctrl Tab, Ctrl Shift Tab | Next tab, the one before |
| Ctrl Shift ↑, ↓ | Choose the block above, below |
| Esc | Let go of the chosen block |
| Ctrl Shift Enter | The menu of the block |
| Ctrl Shift R | Run the block again |
| Ctrl +, Ctrl −, Ctrl 0, also in the number pad | Larger, smaller, usual letters |
| Shift Page Up, Page Down, End | Back, forward, to the end |

---

## Examples

```rust
use beonux_terminal::colours::Theme;
use beonux_terminal::terminal::Terminal;

fn title(written: &[u8], theme: Theme) -> String {
    let mut terminal = Terminal::new(24, 80, 1_000, theme);
    terminal.write(written);
    terminal.title().to_owned()
}
```

[A complete example](examples/blocks.rs) prints each command with its result: `cargo run --example blocks`.

---

## When not to use beonux-terminal

Do not use it yet when you need shortcuts of your own, or pictures that move.

---

## Development

```sh
make test
make coverage
```

[The guide](DEVELOPMENT.md) lists every command and what it needs.

---

## Security

No crate that runs in the terminal has `unsafe` code. One small crate beside it does, for programs in C and Swift such as the Mac app in `macos/`, which no release has yet; a call from there cannot be checked by Rust. The app uses no network. Five fuzz targets send the engine whatever comes. Report a weakness [privately](SECURITY.md).

---

## Documentation

- [User manual](docs/USER-MANUAL.md). Its page in the Beonux handbook is prepared and has no address yet.
- [The design](docs/DESIGN.md)
- [The architecture, and where to find what](docs/ARCHITECTURE.md)
- [The threat model](docs/THREAT_MODEL.md)
- [Benchmarks](docs/BENCHMARKS.md)
- [Packaging, for distributions](docs/PACKAGING.md)
- [Dependencies, each with its reason](docs/DEPENDENCIES.md)
- [The guide for developers](DEVELOPMENT.md)
- [Decisions](docs/adr), and [the plan](docs/IMPLEMENTATION-PLAN.md)
- [How to contribute](CONTRIBUTING.md)
- [Beonux organisation](https://github.com/beonux)

---

## Stability guarantees

None before the first release: everything can change. From then on the changelog names whatever stops working as before: an option, a setting, a key, a function of the engine, or how the screen shows the same bytes.

The oldest Rust goes up only in a release that says so. The engine and the session follow Debian Stable. The window follows the `gtk4` crate, which needs a newer one.

---

## License

Beonux Terminal is under [GPL 3.0 or later](LICENSE). Its engine, `session/`, `border/` and the tools around it, such as tests and scripts, are under [MIT](LICENSES/MIT.txt) or [Apache 2.0](LICENSES/Apache-2.0.txt), as you prefer.
