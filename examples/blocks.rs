// SPDX-License-Identifier: MIT OR Apache-2.0
//! Reads what a shell with marks writes, and prints each command with its result. It needs no
//! window: `cargo run --example blocks`.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use beonux_terminal::block::Stage;
use beonux_terminal::colours::Theme;
use beonux_terminal::terminal::Terminal;

/// What a shell writes for two commands. The second one fails.
const WRITTEN: &str = "\x1b]133;A\x07$ \x1b]133;B\x07echo hello\r\n\
    \x1b]133;C;cmdline_url=echo%20hello\x07hello\r\n\x1b]133;D;0\x07\
    \x1b]133;A\x07$ \x1b]133;B\x07false\r\n\
    \x1b]133;C;cmdline_url=false\x07\x1b]133;D;1\x07";

fn main() {
    let theme = Theme {
        text: [230; 3],
        ground: [20; 3],
        cursor: [230; 3],
        numbered: [[128; 3]; 16],
    };
    let mut terminal = Terminal::new(24, 80, 1_000, theme);
    terminal.write(WRITTEN.as_bytes());
    let last = terminal.blocks().last().map_or(0, |block| block.number);
    for block in (1..=last).filter_map(|number| terminal.blocks().numbered(number)) {
        let output = terminal.output(block.number).unwrap_or_default();
        if let Stage::Ended { exit, .. } = block.stage {
            println!(
                "{:<12} ended with {exit:?}, wrote {output:?}",
                block.command
            );
        }
    }
}
