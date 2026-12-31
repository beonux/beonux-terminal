// SPDX-License-Identifier: MIT OR Apache-2.0
//! Reads base64, in which programs send text for the clipboard, and pictures.

/// No digit.
const WRONG: u8 = 0xFF;
/// The value of each byte. A picture has millions of them, so nothing is compared.
const VALUES: [u8; 256] = values();

const fn values() -> [u8; 256] {
    let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut values = [WRONG; 256];
    let mut place = 0;
    while place < digits.len() {
        values[digits[place] as usize] = place as u8;
        place += 1;
    }
    values
}

/// Three bytes from four digits, and all values together: every one is below 64, so a wrong digit
/// shows in the highest bits.
fn group(digits: [u8; 4]) -> ([u8; 3], u8) {
    let [one, two, three, four] = digits.map(|digit| VALUES[usize::from(digit)]);
    let bytes = [
        one << 2 | two >> 4,
        two << 4 | three >> 2,
        three << 6 | four,
    ];
    (bytes, one | two | three | four)
}

/// The bytes that this text stands for, or nothing if it is not base64.
pub fn decoded(text: &[u8]) -> Option<Vec<u8>> {
    let text = text.trim_ascii_end();
    let padding = text.iter().rev().take_while(|&&sign| sign == b'=').count();
    let digits = &text[..text.len() - padding];
    if padding > 2 || digits.len() % 4 == 1 {
        return None;
    }
    let mut bytes = Vec::with_capacity(digits.len().div_ceil(4) * 3);
    let mut seen = 0;
    for part in digits.chunks(4) {
        // The last group may have fewer digits, and then holds one byte less than it has.
        let mut whole = *b"AAAA";
        whole[..part.len()].copy_from_slice(part);
        let (three, values) = group(whole);
        seen |= values;
        bytes.extend_from_slice(&three[..part.len() - 1]);
    }
    (seen < 64).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_digit_has_its_value() {
        assert_eq!(values(), VALUES);
        assert_eq!(VALUES.iter().filter(|&&value| value < 64).count(), 64);
        let ends = *b"AZaz09+/";
        let ends = ends.map(|digit| VALUES[usize::from(digit)]);
        assert_eq!(ends, [0, 25, 26, 51, 52, 61, 62, 63]);
    }
}
