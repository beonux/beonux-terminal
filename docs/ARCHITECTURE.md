<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Architecture (`beonux-terminal`)

Four crates, and where to find what. [The design](DESIGN.md#how-it-is-built) has the picture of how text reaches the screen, what must hold, and why.

| Folder | Crate | What it does | What it may use |
| :--- | :--- | :--- | :--- |
| `src/` | `beonux-terminal` | The engine: reads what a program writes, and keeps the screen, the history and the commands | Nothing but Rust itself |
| `session/` | `beonux-terminal-session` | Starts the shell with its own terminal line, and has the files that bash and zsh read | `rustix` |
| `app/` | `beonux-terminal-app` | The window: drawing, tabs, keys, search, notices | The two above, `gtk4`, and `beonux-look` and `beonux-texts` of [beonux-common](https://github.com/beonux/beonux-common) |
| `border/` | `beonux-terminal-border` | The engine for programs in C and Swift. The window does not use it | The engine |

Each crate knows only those that the last column names. So the engine can be tested and attacked without a window.

## Where to look

| You want to change | Look in |
| :--- | :--- |
| What an escape sequence does | `src/reader.rs` finds it, `src/terminal/` obeys it |
| How lines are kept and broken anew | `src/history.rs`, `src/layout.rs` |
| What is typed or pasted | `src/keys.rs` |
| When a picture is drawn | `app/src/budget.rs` |
| How a line is drawn | `app/src/view/paint.rs`, `app/src/view/glyphs.rs` |
| What comes back after a crash | `src/places.rs` reads and writes it, `app/src/keeper.rs` keeps the file |
| How a shell starts | `session/src/shell.rs`, and `session/src/main.rs`, which becomes the shell |
| The words of the window in French | `app/src/french.txt` |

## Beside the code

| Folder | What it has |
| :--- | :--- |
| `tests/`, `session/tests/`, `app/tests/` | Tests of each crate. Those with a window run on a hidden screen |
| `fuzz/` | Six targets that send whatever comes |
| `proofs/` | Models of four rules, [checked by Lean](DESIGN.md#what-is-proved) |
| `benches/`, `scripts/measure_work.py` | The speed, and the limits for work and memory |

[Decisions](adr) says why there is one way of drawing, a second program for the shell, and an engine without crates. [The threat model](THREAT_MODEL.md) says what a program in the terminal could try.
