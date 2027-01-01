// SPDX-License-Identifier: MIT OR Apache-2.0
//! Packs bytes that repeat themselves into little room, and back.
//!
//! What came before is not written again: a few bytes say how far back it is and how long. Each
//! piece is a byte with two lengths, new bytes as they are, two bytes for the way back, and so on.
//! The last piece has new bytes only. This is the block format of LZ4, in our own words: it packs
//! a line of a program to about a fifth, and takes less than a millisecond for thousands of them.

/// The format counts from here. It could name four bytes, but the time is better spent on six.
const SHORTEST: usize = 4;
/// How many bytes are looked at to find a repetition.
const WANTED: usize = 6;
/// As far back as two bytes can say.
const FARTHEST: usize = 65_535;
/// A length from here on goes on in the next bytes.
const LONG: usize = 15;
/// How many places are remembered, as a power of two.
const BITS: u32 = 13;
/// After so many places without a repetition, the steps get longer.
const PATIENCE: usize = 4;

/// Where six bytes were seen the last time, counted from 1.
#[derive(Debug)]
pub(crate) struct Places([u32; 1 << BITS]);

impl Places {
    pub const fn new() -> Self {
        Self([0; 1 << BITS])
    }

    /// Notes these bytes here, and says where others like them were.
    fn note(&mut self, wanted: u64, at: usize) -> Option<usize> {
        // The golden ratio spreads them well.
        let slot = wanted.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - BITS);
        let before = std::mem::replace(&mut self.0[slot as usize], at as u32 + 1);
        (before as usize).checked_sub(1)
    }
}

/// Bytes that came before: how far back they begin, and how many they are.
type Repetition = (usize, usize);

fn eight(bytes: &[u8], at: usize) -> Option<u64> {
    let eight = bytes[at..].first_chunk()?;
    Some(u64::from_le_bytes(*eight))
}

/// The bytes that a repetition has to begin with.
fn wanted(bytes: &[u8], at: usize) -> Option<u64> {
    eight(bytes, at).map(|eight| eight << (64 - 8 * WANTED))
}

/// How many bytes are the same at the start of both. Eight are compared at once.
fn same(old: &[u8], new: &[u8]) -> usize {
    let eights = old.chunks_exact(8).zip(new.chunks_exact(8));
    let whole = 8 * eights.take_while(|(old, new)| old == new).count();
    whole + same_of_few(&old[whole..], &new[whole..])
}

/// The same for bytes of which one of the first eight differs, or that end before.
fn same_of_few(old: &[u8], new: &[u8]) -> usize {
    if let (Some(old), Some(new)) = (eight(old, 0), eight(new, 0)) {
        return (old ^ new).trailing_zeros() as usize / 8;
    }
    let pairs = old.iter().zip(new);
    pairs.take_while(|(old, new)| old == new).count()
}

fn repetition(bytes: &[u8], at: usize, places: &mut Places) -> Option<Repetition> {
    let begin = wanted(bytes, at)?;
    let before = places.note(begin, at)?;
    let back = at - before;
    let is_one = back <= FARTHEST && wanted(bytes, before) == Some(begin);
    is_one.then(|| (back, same(&bytes[before..], &bytes[at..])))
}

/// The part of a length that does not fit into the first byte.
fn put_rest(length: usize, packed: &mut Vec<u8>) {
    if let Some(rest) = length.checked_sub(LONG) {
        packed.resize(packed.len() + rest / 255, 255);
        packed.push((rest % 255) as u8);
    }
}

fn put(new: &[u8], repetition: Option<Repetition>, packed: &mut Vec<u8>) {
    let longer = repetition.map_or(0, |(_, length)| length - SHORTEST);
    packed.push((new.len().min(LONG) << 4 | longer.min(LONG)) as u8);
    put_rest(new.len(), packed);
    packed.extend_from_slice(new);
    if let Some((back, _)) = repetition {
        packed.extend_from_slice(&(back as u16).to_le_bytes());
        put_rest(longer, packed);
    }
}

/// Adds the packed bytes at the end of `packed`.
pub(crate) fn pack(bytes: &[u8], places: &mut Places, packed: &mut Vec<u8>) {
    places.0.fill(0);
    let (mut at, mut from, mut missed) = (0, 0, 0_usize);
    while at < bytes.len() {
        if let Some(found) = repetition(bytes, at, places) {
            put(&bytes[from..at], Some(found), packed);
            at += found.1;
            (from, missed) = (at, 0);
        } else {
            missed += 1;
            at += missed.div_ceil(PATIENCE);
        }
    }
    put(&bytes[from..], None, packed);
}

/// Bytes that are read from their beginning.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Source<'a>(pub &'a [u8]);

impl<'a> Source<'a> {
    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|one| one[0])
    }

    /// A number of any size. Small ones take one byte.
    pub fn number(&mut self) -> Option<u64> {
        let mut number = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            number |= u64::from(byte & 127) << shift;
            if byte < 128 {
                return Some(number);
            }
        }
        None
    }

    fn length(&mut self, first: u8) -> Option<usize> {
        let mut length = usize::from(first);
        let mut is_longer = length == LONG;
        while is_longer {
            let more = self.byte()?;
            length += usize::from(more);
            is_longer = more == 255;
        }
        Some(length)
    }
}

/// Writes a number so that [`Source::number`] reads it.
pub(crate) fn put_number(mut number: u64, bytes: &mut Vec<u8>) {
    while number > 127 {
        bytes.push(number as u8 | 128);
        number >>= 7;
    }
    bytes.push(number as u8);
}

/// Repeats what begins so far back. It may reach into what it writes itself.
fn repeat(bytes: &mut Vec<u8>, back: usize, length: usize) -> Option<()> {
    let from = bytes.len().checked_sub(back).filter(|_| back > 0)?;
    let mut left = length;
    while left > 0 {
        let part = left.min(bytes.len() - from);
        bytes.extend_from_within(from..from + part);
        left -= part;
    }
    Some(())
}

/// Adds what was packed at the end of `bytes`. Nothing if that was never packed here.
pub(crate) fn unpack(packed: &[u8], bytes: &mut Vec<u8>) -> Option<()> {
    let mut source = Source(packed);
    loop {
        let lengths = source.byte()?;
        let new = source.length(lengths >> 4)?;
        bytes.extend_from_slice(source.take(new)?);
        if source.0.is_empty() {
            return Some(());
        }
        let back = source.take(2)?;
        let back = u16::from_le_bytes([back[0], back[1]]);
        let length = source.length(lengths & 15)? + SHORTEST;
        repeat(bytes, back.into(), length)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there_and_back(bytes: &[u8]) -> usize {
        let (mut packed, mut again) = (Vec::new(), Vec::new());
        pack(bytes, &mut Places::new(), &mut packed);
        assert_eq!(unpack(&packed, &mut again), Some(()));
        assert!(again == bytes, "{} bytes came back changed", bytes.len());
        packed.len()
    }

    /// Bytes that look like chance, of so many kinds, and are the same each time.
    fn chance(count: usize, kinds: u64) -> Vec<u8> {
        let mut state = 88_172_645_463_325_252_u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 9) % kinds
        };
        (0..count).map(|_| next() as u8).collect()
    }

    #[test]
    fn bytes_of_every_length_come_back() {
        for length in 0..600 {
            there_and_back(&vec![b'x'; length]);
            there_and_back(&chance(length, 2));
            there_and_back(&chance(length, 256));
        }
    }

    #[test]
    fn what_repeats_itself_gets_small() {
        let lines: String = (0..1000)
            .map(|n| format!("line {n} of an answer\n"))
            .collect();
        assert!(there_and_back(lines.as_bytes()) < lines.len() / 3);
        assert!(there_and_back(&vec![0; 1_000_000]) < 4000);
    }

    #[test]
    fn what_never_repeats_hardly_grows() {
        let bytes = chance(100_000, 256);
        assert!(there_and_back(&bytes) < 100_500);
    }

    #[test]
    fn what_is_too_far_back_is_written_again() {
        let part = chance(300, 256);
        let between = vec![7; FARTHEST];
        there_and_back(&[&part[..], &between, &part].concat());
    }

    #[test]
    fn bytes_that_were_never_packed_are_refused() {
        // Nothing; too few new bytes; no way back; one that leads to nowhere; no end of a length.
        let broken: [&[u8]; 6] = [
            &[],
            &[0x20, 1],
            &[0x10, 1, 1],
            &[0x10, 1, 0, 0],
            &[0x10, 1, 2, 0],
            &[0xF0, 255],
        ];
        for packed in broken {
            assert_eq!(unpack(packed, &mut Vec::new()), None, "{packed:?}");
        }
        assert_eq!(unpack(&[0x1F, 1, 1, 0], &mut Vec::new()), None);
    }

    #[test]
    fn numbers_of_every_size_come_back() {
        for number in [0, 1, 127, 128, 300, u64::from(u32::MAX), u64::MAX] {
            let mut bytes = Vec::new();
            put_number(number, &mut bytes);
            assert_eq!(Source(&bytes).number(), Some(number));
            assert_eq!(Source(&bytes[1..]).number().is_none(), number < 128);
        }
        assert_eq!(Source(&[255; 20]).number(), None);
    }
}
