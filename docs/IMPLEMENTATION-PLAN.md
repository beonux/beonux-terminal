<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Plan of beonux-terminal

As of 31 December 2026, for version 0.0.1. Nothing is released yet.

## Done

| Step | What it is | Shown by |
| :--- | :--- | :--- |
| 1 | The engine: what programs write, the screen, the history, the blocks | `make test`, `make coverage`, `make fuzz` |
| 2 | The session: bash, zsh, fish and other shells | [everyday.rs](../session/tests/everyday.rs), [shells.rs](../session/tests/shells.rs) |
| 3 | The window: tabs, blocks, search, light and dark, English and French | `make window` |
| 4 | One limit for the work of all windows | [budget.rs](../app/tests/budget.rs), `make work` |
| 5 | Four rules, proved on models | [proofs](../proofs) |
| 6 | The border for C and Swift | [border](../border) |
| 7 | The default terminal in the image of Beonux | the image test of beonux-core |
| 8 | `make install`, `make uninstall`, a manual page, completions, recipes for Arch, Debian, Fedora and Ubuntu | `make verify-install`, [PACKAGING.md](PACKAGING.md) |
| 9 | A trial of a release: source, crates, programs for two processors, a list of parts, checksums, and each package tried in a clean system | [release.yml](../.github/workflows/release.yml) |

## Left

| What | Why it is open |
| :--- | :--- |
| Homebrew, Nix and Flathub | They need a release that can be downloaded. The Mac app is for 0.0.2 |
| A real Raspberry Pi | Tests ran on 64-bit ARM in the CI only, never on the board itself |
| A real screen, by a person | The tests use a hidden screen and a virtual computer |
| The window as a crate | Its tests read files outside of its own package |

## The work of eight busy windows

The limit is 5 percent of one core. In the case "eight builds" of `scripts/measure_work.py`, eight windows each write three lines 60 times a second. All numbers are from one computer, on 31 December 2026.

| Version | Work, in percent of one core |
| :--- | :--- |
| `168342a`, in the image of 04:15 | 4.2 to 6.2: around the limit, and sometimes above. `a2ed268` before it was the same |
| `4ea7275`, where the readers of unused windows wake up less | 3.1 to 4.5, in six runs |

In the image `dev.259` it was 4.6 percent with eight windows, 2.9 with one, and 3.5 in the overview, on a virtual computer.

With eight AI agents the same version took 3.2 to 5.0 in four runs, so there the limit holds with no room to spare. One window took 1.7 to 3.2.

What is left of it is mostly drawing, which its budget holds at 3 percent. The measurement has to be repeated on a slower computer.

## Later versions

- 0.0.2: the Mac app in Swift, on the border that is there.
- Blocks in a shell that was started by hand inside another one.
- An AI agent, workflows, several terminals in one tab, and the return of a session. The owner put tabs and blocks first.
- Shortcuts of one's own, and pictures.

## What the owner decides

- The release. A signed tag makes a draft, and only the owner publishes it.
- crates.io. `publish = false` stays until the whole family is released together. beonux-common goes first, as crates.io takes no dependency from Git.
