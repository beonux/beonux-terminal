# Beonux Terminal Agent Instructions

beonux-terminal is the terminal of Beonux 0.0.1. What it shares with the other apps is in beonux-common.

- **Versioning:** Starts at `0.0.1` and increments by `0.0.1`.
- **Branching:** Work on `feat/v<next-version>`; `main` stays empty until PR merge.
- **Design:** `docs/DESIGN.md` says what must hold. Change it before the code when they differ.
- **Verification:** Run `make test`, `make coverage`, `make window`, `make bench` and `make work`, and name what you did not run.
- **Limits:** At most 5 percent of one processor core with busy windows, and the memory in `scripts/measure_work.py`: 20 MB for eight shells that write without an end. One way of drawing only: GTK on the graphics chip.
- **Unsafe code:** Every crate forbids it. Only `border/`, the calls for the Mac app, is an exception: each piece says why it is sound.
- **Dependencies:** The engine uses none. A new one needs the owner's yes by name. Approved: `gtk4` for the window, `rustix` for the session, `libfuzzer-sys` for the fuzz targets.
- **Names:** Functions and tests follow section 18 of the standards; `make names` checks them.
- **Proofs:** `sorry`, `admit`, `axiom` and `native_decide` stay out. Say "proved" only for what a theorem in `proofs/` states.
