// SPDX-License-Identifier: MIT OR Apache-2.0
//! Reads base64, in which programs send text for the clipboard.

/// The bytes that this text stands for, or nothing if it is not base64.
pub fn decoded(text: &[u8]) -> Option<Vec<u8>> {
    let text = text.trim_ascii_end();
    let padding = text.iter().rev().take_while(|&&sign| sign == b'=').count();
    let digits = &text[..text.len() - padding];
    if padding > 2 {
        return None;
    }
    let mut bytes = Vec::with_capacity(digits.len());
    for group in digits.chunks(4) {
        bytes.extend_from_slice(&whole_bytes(group)?);
    }
    Some(bytes)
}

/// What a group of up to four digits holds: one byte less than it has digits.
fn whole_bytes(group: &[u8]) -> Option<Vec<u8>> {
    let mut bits = 0;
    for &sign in group {
        bits = bits << 6 | value(sign)?;
    }
    bits <<= 6 * (4 - group.len());
    let whole = 1..group.len();
    (!whole.is_empty()).then(|| bits.to_be_bytes()[whole].to_vec())
}

fn value(sign: u8) -> Option<u32> {
    let value = match sign {
        b'A'..=b'Z' => sign - b'A',
        b'a'..=b'z' => sign - b'a' + 26,
        b'0'..=b'9' => sign - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    };
    Some(value.into())
}
