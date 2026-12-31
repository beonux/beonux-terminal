// SPDX-License-Identifier: MIT OR Apache-2.0
//! What an order for a picture says.

use crate::base64;
use crate::pictures::{is_reasonable, Bytes, Format, Name, Picture, MOST_BYTES};
use crate::screen::LARGEST;

/// What went wrong, as the program is told.
pub type Fault = &'static str;

/// An order: a value for each letter, or 0. A value that is a letter itself is kept as its code.
#[derive(Clone, Debug)]
pub struct Order([u32; 128]);

impl Order {
    pub fn read(text: &[u8]) -> Option<Self> {
        let mut order = Self([0; 128]);
        let parts = text.split(|&byte| byte == b',');
        for part in parts.filter(|part| !part.is_empty()) {
            let (key, value) = pair(part)?;
            *order.0.get_mut(usize::from(key))? = value;
        }
        Some(order)
    }

    pub const fn get(&self, key: u8) -> u32 {
        self.0[key as usize]
    }

    /// A letter, or this one if there is none.
    pub fn letter(&self, key: u8, usual: u8) -> u8 {
        match self.get(key) {
            0 => usual,
            value => u8::try_from(value).unwrap_or(0),
        }
    }

    fn is_packed(&self) -> Result<bool, Fault> {
        match self.letter(b'o', b' ') {
            b' ' => Ok(false),
            b'z' => Ok(true),
            _ => Err("EINVAL:unknown packing"),
        }
    }

    /// How the pixels are written, and how many they are. A file says it itself.
    fn look(&self, bytes: &[u8], is_packed: bool) -> Result<(Format, [u32; 2]), Fault> {
        let told = [self.get(b's'), self.get(b'v')];
        match self.get(b'f') {
            0 | 32 => Ok((Format::Rgba, told)),
            24 => Ok((Format::Rgb, told)),
            100 if !is_packed => {
                let size = png_size(bytes).ok_or("EBADPNG:no PNG file")?;
                Ok((Format::Png, size))
            }
            _ => Err("EINVAL:unknown format"),
        }
    }

    /// The part of a picture that it asks for, if there is something in it.
    pub fn part(&self, [width, height]: [u32; 2]) -> Option<[u32; 4]> {
        let side = |whole: u32, start: u32, length: u32| {
            let rest = whole.checked_sub(start).filter(|&rest| rest > 0)?;
            Some(if length == 0 { rest } else { length.min(rest) })
        };
        let (left, top) = (self.get(b'x'), self.get(b'y'));
        let wide = side(width, left, self.get(b'w'))?;
        let high = side(height, top, self.get(b'h'))?;
        Some([left, top, wide, high])
    }

    /// How many columns and rows a part of this size gets. A side that is not told follows the other.
    pub fn size(&self, own: [f32; 2]) -> [f32; 2] {
        let size = match [self.get(b'c') as f32, self.get(b'r') as f32] {
            [0.0, 0.0] => own,
            [columns, 0.0] => [columns, own[1] * columns / own[0]],
            [0.0, rows] => [own[0] * rows / own[1], rows],
            both => both,
        };
        size.map(|side| side.min(LARGEST as f32))
    }

    pub const fn name(&self) -> Name {
        Name {
            id: self.get(b'i'),
            number: self.get(b'I'),
        }
    }
}

/// A letter, and its value: `i=5` or `a=T`.
fn pair(part: &[u8]) -> Option<(u8, u32)> {
    let (&[key, b'='], value) = part.split_at_checked(2)? else {
        return None;
    };
    let value = match value {
        &[letter] if letter.is_ascii_alphabetic() => letter.into(),
        _ => number(std::str::from_utf8(value).ok()?)?,
    };
    Some((key, value))
}

/// A number, of which only the depth may be below 0.
fn number(text: &str) -> Option<u32> {
    let below = || text.parse::<i32>().ok().map(|number| number as u32);
    text.parse().ok().or_else(below)
}

/// A picture that comes in several pieces.
#[derive(Debug)]
pub struct Coming {
    pub order: Order,
    bytes: Vec<u8>,
    fault: Option<Fault>,
}

impl Coming {
    pub const fn new(order: Order) -> Self {
        Self {
            order,
            bytes: Vec::new(),
            fault: None,
        }
    }

    pub fn add(&mut self, text: &[u8]) {
        let bytes = base64::decoded(text);
        self.fault = self.fault.or(match &bytes {
            None => Some("EINVAL:this is not base64"),
            Some(bytes) if self.bytes.len() + bytes.len() > MOST_BYTES => {
                Some("EFBIG:the picture is too large")
            }
            Some(_) => None,
        });
        match bytes {
            Some(bytes) if self.fault.is_none() => self.bytes.extend_from_slice(&bytes),
            _ => self.bytes = Vec::new(),
        }
    }

    /// The picture, if everything about it makes sense.
    pub fn picture(self) -> Result<Picture, Fault> {
        let order = &self.order;
        self.fault.map_or(Ok(()), Err)?;
        if order.letter(b't', b'd') != b'd' {
            return Err("EBADF:only pictures that come with their bytes");
        }
        let is_packed = order.is_packed()?;
        let (format, size) = order.look(&self.bytes, is_packed)?;
        if !is_reasonable(size) {
            return Err("EINVAL:a size that cannot be shown");
        }
        let mut bytes = self.bytes;
        if let Some(whole) = length(format, size).filter(|_| !is_packed) {
            if bytes.len() < whole {
                return Err("ENODATA:pixels are missing");
            }
            bytes.truncate(whole);
        }
        bytes.shrink_to_fit();
        let bytes = Bytes::from(bytes);
        Ok(Picture {
            size,
            format,
            is_packed,
            bytes,
        })
    }
}

/// How many bytes the pixels take, unless it is a file.
fn length(format: Format, [width, height]: [u32; 2]) -> Option<usize> {
    let pixels = width as usize * height as usize;
    format.depth().map(|depth| pixels * depth)
}

/// The size of a PNG file, which stands at its start.
fn png_size(bytes: &[u8]) -> Option<[u32; 2]> {
    let rest = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")?;
    let (width, rest) = rest.split_first_chunk()?;
    let height = rest.first_chunk()?;
    Some([u32::from_be_bytes(*width), u32::from_be_bytes(*height)])
}
