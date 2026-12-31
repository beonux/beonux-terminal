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
| 8 | `make install`, `make uninstall`, a manual page, recipes for Arch, Debian and Ubuntu | `make verify-install`, [PACKAGING.md](PACKAGING.md) |
| 9 | A trial of a release: source, crates, programs for two processors, a list of parts, checksums | [release.yml](../.github/workflows/release.yml) |

## Left

| What | Why it is open |
| :--- | :--- |
| A real Raspberry Pi | Tests ran on 64-bit ARM in the CI only, never on the board itself |
| A real screen, by a person | The tests use a hidden screen and a virtual computer |
| The window as a crate | Its tests read files outside of its own package |

## Later versions

- 0.0.2: the Mac app in Swift, on the border that is there.
- Blocks in a shell that was started by hand inside another one.
- An AI agent, workflows, several terminals in one tab, and the return of a session. The owner put tabs and blocks first.
- Shortcuts of one's own, and pictures.

## What the owner decides

- The release. A signed tag makes a draft, and only the owner publishes it.
- crates.io. `publish = false` stays until the whole family is released together. beonux-common goes first, as crates.io takes no dependency from Git.
