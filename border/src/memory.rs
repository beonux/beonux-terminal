// SPDX-License-Identifier: MIT OR Apache-2.0
//! Reading and writing where the caller says.

/// What the caller hands over: `length` items, or none if there is no place.
///
/// # Safety
///
/// `from` is null or has `length` items, which nobody changes as long as they are in use here.
pub unsafe fn items<'a, Item>(from: *const Item, length: usize) -> &'a [Item] {
    if from.is_null() {
        return &[];
    }
    // SAFETY: it is not null, and the caller promises the rest.
    unsafe { std::slice::from_raw_parts(from, length) }
}

/// Copies all of these to the caller if there is room for them. Says how many they are, and whether
/// they were copied.
///
/// # Safety
///
/// `to` is null or has room for `room` items, and none of them is among those that are copied.
pub unsafe fn give<Item: Copy>(from: &[Item], to: *mut Item, room: usize) -> (usize, bool) {
    let fits = !to.is_null() && from.len() <= room;
    if fits {
        // SAFETY: there is room for all of them, as was just seen, and the caller promises that the
        // two places are apart.
        unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), to, from.len()) };
    }
    (from.len(), fits)
}
