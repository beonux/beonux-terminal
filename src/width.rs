// SPDX-License-Identifier: MIT OR Apache-2.0
//! How many columns a character takes.

mod table;

/// 0 for a mark that joins the character before it, 2 for a wide one such as `日`, otherwise 1.
#[must_use]
pub fn width(character: char) -> usize {
    let code = character as usize;
    let block = usize::from(table::PLACES[code >> 8]);
    let four = table::BLOCKS[block * 64 + (code >> 2 & 63)];
    usize::from(four >> (2 * (code & 3)) & 3)
}
