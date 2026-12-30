<!--
SPDX-License-Identifier: MIT OR Apache-2.0
-->
# beonux-terminal-border

The engine of the [Beonux terminal](https://github.com/beonux/beonux-terminal) for programs in C and
Swift. `include/beonux_terminal.h` declares every function.

This is the only part of the terminal with unsafe code, because Rust cannot check a call from C.
Each piece says why it is sound.

## Licence

MIT or Apache-2.0, as you prefer.
