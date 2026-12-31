<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# ADR 0003: An engine without other crates

- **Status:** Accepted
- **Date:** 2026-12-30
- **Decided by:** Sebastien Rousseau, who approves each dependency by name

## Context

There are good crates that read what programs write to a terminal, such as `vte` and `alacritty_terminal`. They bring their own idea of the screen and its history. We need blocks, and a history whose memory has a limit.

## Decision

The engine is our own and uses only the standard library. The window uses `gtk4`, and the session `rustix`.

## What follows

- The engine builds with the Rust of Debian Stable, and can be used from C and Swift.
- Every fault in it is ours to find. Five fuzz targets, a coverage of 100 percent and proofs about four rules are there for that.
- What other terminals have learned over years may still be missing. [What is missing](../DESIGN.md#what-is-missing) names what we know of.
