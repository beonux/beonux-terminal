// SPDX-License-Identifier: MIT OR Apache-2.0
//! The addresses of links (OSC 8). A style only holds their number.

use std::collections::HashMap;
use std::sync::Arc;

/// The longest address that browsers and other terminals accept.
const LONGEST: usize = 2083;
/// The most bytes of all addresses together.
const MOST_BYTES: usize = 4 << 20;

/// Every address once. A number never changes its meaning, so an old line cannot lead elsewhere.
#[derive(Debug, Default)]
pub struct Links {
    addresses: Vec<Arc<str>>,
    numbers: HashMap<Arc<str>, u16>,
    bytes: usize,
}

impl Links {
    /// The number of this address, or 0 if it is not kept.
    pub fn number(&mut self, address: &str) -> u16 {
        if let Some(&number) = self.numbers.get(address) {
            return number;
        }
        let is_kept = !address.is_empty()
            && address.len() <= LONGEST
            && !address.contains(char::is_control)
            && self.bytes + address.len() <= MOST_BYTES;
        let Some(number) = u16::try_from(self.addresses.len() + 1)
            .ok()
            .filter(|_| is_kept)
        else {
            return 0;
        };
        let address: Arc<str> = address.into();
        self.bytes += address.len();
        self.addresses.push(Arc::clone(&address));
        self.numbers.insert(address, number);
        number
    }

    /// The address with this number.
    pub fn address(&self, number: u16) -> Option<&str> {
        self.addresses
            .get(usize::from(number).checked_sub(1)?)
            .map(|address| &**address)
    }
}
