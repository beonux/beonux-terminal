<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# ADR 0002: A second program starts the shell

- **Status:** Accepted
- **Date:** 2026-12-30
- **Decided by:** the agent that works on this repository, within the owner's rule that no crate has `unsafe` code

## Context

A shell needs a terminal of its own. The usual way is code that runs between `fork` and `exec`, and in Rust that is `unsafe`.

## Decision

A small program, `beonux-terminal-start`, takes the new terminal as its own and then becomes the shell. The window only starts it.

## What follows

- The engine, the session and the window forbid `unsafe` code.
- Two programs have to be installed, and the window must find the second one. It looks beside itself and in `lib/beonux-terminal` beside its folder `bin`.
- Starting a shell costs one more start of a small program.
