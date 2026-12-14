// SPDX-License-Identifier: GPL-2.0-or-later
//! Validate an AES-CTR media range; neither keys nor media leave BoringSSL.
fn plan(pos: i64, count: i64, start: i32, cap: i64) -> Option<(u32, i32)> {
    if pos < 0
        || count < 0
        || start < 0
        || count.checked_add(i64::from(start))? > cap
        || pos.checked_add(count)? > (1i64 << 36)
    {
        return None;
    }
    Some(((pos / 16) as u32, (pos % 16) as i32))
}
// The destination has room for four bytes, never a caller's IV.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_ctr_region(
    pos: i64,
    count: i64,
    start: i32,
    capacity: i64,
    counter: *mut u8,
) -> i32 {
    let Some((block, skip)) = plan(pos, count, start, capacity) else {
        return -1;
    };
    if counter.is_null() {
        return -1;
    }
    unsafe { std::ptr::copy_nonoverlapping(block.to_be_bytes().as_ptr(), counter, 4) }
    skip
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_offsets() {
        for pos in [
            0,
            1,
            15,
            16,
            17,
            i32::MAX as i64,
            (5i64 << 30) + 7,
            (1i64 << 36) - 1,
        ] {
            let mut b = [0; 4];
            let s = unsafe { tgc_ctr_region(pos, 1, 3, 4, b.as_mut_ptr()) };
            assert_eq!(i64::from(u32::from_be_bytes(b)) * 16 + i64::from(s), pos);
        }
    }
    #[test]
    fn invalid_offsets() {
        for x in [
            (-1, 0, 0, 1),
            (0, 9, 2, 10),
            (0, -1, 0, 1),
            (0, 0, -1, 1),
            (i64::MAX, 1, 0, 1),
            ((1i64 << 36) - 1, 2, 0, 2),
        ] {
            assert!(plan(x.0, x.1, x.2, x.3).is_none());
        }
    }
}
