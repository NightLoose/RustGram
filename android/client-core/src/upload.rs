// SPDX-License-Identifier: GPL-2.0-or-later
//! FileUploadOperation planning. The high word is the chunk size in bytes,
//! the low word is the maximum number of parallel requests. Zero is invalid.
#[unsafe(no_mangle)]
pub extern "C" fn tgc_upload_plan(bytes: i64, parts: i64, big: bool, slow: bool) -> u64 {
    if bytes < 0 || parts <= 0 {
        return 0;
    }
    let min_kb = if slow {
        32
    } else if big {
        512
    } else {
        128
    };
    let needed = (bytes as u64).div_ceil(parts as u64).div_ceil(1024);
    // Telegram parts are power-of-two multiples of 1 KiB up to 512 KiB.
    if needed > 512 {
        return 0;
    }
    let kb = needed.max(min_kb).next_power_of_two();
    let requests = if slow { 1 } else { 8192 / kb };
    (kb << 42) | requests
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_upload_count(bytes: i64, chunk: i32, big: bool, deferred: bool) -> i32 {
    if bytes < 0 || chunk <= 0 {
        return -1;
    }
    let chunk = chunk as u64;
    let first = if big { chunk } else { 1024 };
    let n = if deferred {
        1 + (bytes as u64).saturating_sub(first).div_ceil(chunk)
    } else {
        (bytes as u64).div_ceil(chunk)
    };
    i32::try_from(n).unwrap_or(-1)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_upload_lane(load: *const i32, count: u32, sequence: u32) -> i32 {
    if load.is_null() || count == 0 || count > isize::MAX as u32 / 4 {
        return -1;
    }
    // SAFETY: count was checked against the length of the borrowed Java array.
    let load = unsafe { std::slice::from_raw_parts(load, count as usize) };
    let start = (sequence % count) as usize;
    (start..load.len())
        .chain(0..start)
        .min_by_key(|i| load[*i])
        .map_or(-1, |i| i as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plans_respect_limits() {
        assert_eq!(
            tgc_upload_plan(3 << 20, 4000, false, false),
            (131072 << 32) | 64
        );
        assert_eq!(
            tgc_upload_plan(4000 * 524288, 4000, true, false),
            (524288 << 32) | 16
        );
        assert_eq!(tgc_upload_plan(1, 1, false, true), (32768 << 32) | 1);
        assert_eq!(tgc_upload_plan(10, 0, true, true), 0);
        assert_eq!(tgc_upload_plan(i64::MAX, 1, false, false), 0);
        assert_eq!(
            tgc_upload_plan(4 << 30, 8192, true, true),
            (524288 << 32) | 1
        );
    }
    #[test]
    fn header_is_counted_once() {
        assert_eq!(tgc_upload_count(1024, 131072, false, true), 1);
        assert_eq!(tgc_upload_count(1025, 131072, false, true), 2);
        assert_eq!(tgc_upload_count(1025, 131072, false, false), 1);
        assert_eq!(tgc_upload_count(4 << 30, 524288, true, true), 8192);
        assert_eq!(tgc_upload_count(4 << 30, 524288, true, false), 8192);
    }
    #[test]
    fn fair_tie_breaks() {
        let load = [2, 1, 1, 3];
        let result = [0, 1, 2, 3, 4].map(|i| unsafe { tgc_upload_lane(load.as_ptr(), 4, i) });
        assert_eq!(result, [1, 1, 2, 1, 1]);
    }
}
