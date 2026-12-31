<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# ADR 0001: One way of drawing, on the graphics chip

- **Status:** Accepted
- **Date:** 2026-12-30
- **Decided by:** Sebastien Rousseau

## Context

The first aim was 10 MB of memory for a window. An empty GTK window on the graphics chip has 13.8 MB of its own on the computer where we measured ([benchmarks](../BENCHMARKS.md)). Drawing with the processor alone takes less memory, but more of the processor.

## Decision

GTK draws on the graphics chip, and there is no second way. The limit for memory was changed to fit.

## What follows

- One way to test, and one that uses little of the processor while programs write all the time.
- Memory stays above 10 MB. `scripts/measure_work.py` holds the limits that we do keep.
- On a computer without a usable graphics chip a driver does its work in software, which takes more of the processor.
