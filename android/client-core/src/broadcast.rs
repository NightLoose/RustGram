// SPDX-License-Identifier: GPL-2.0-or-later
//! Allocation-free Telegram broadcast header and 48 kHz audio scheduling.
use std::slice;
#[repr(C)]
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Header {
    format_offset: usize,
    format_len: usize,
    endpoint_offset: usize,
    endpoint_len: usize,
    rotation: i32,
    offset: usize,
    size: usize,
}
struct Reader<'a> {
    data: &'a [u8],
    cursor: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.cursor.checked_add(n)?;
        let b = self.data.get(self.cursor..end)?;
        self.cursor = end;
        Some(b)
    }
    fn int(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn field(&mut self) -> Option<(usize, usize)> {
        let length = match self.take(1)?[0] {
            254 => {
                let b = self.take(3)?;
                u32::from_le_bytes([b[0], b[1], b[2], 0]) as usize
            }
            n => usize::from(n),
        };
        let start = self.cursor;
        self.take(length)?;
        self.take((4 - self.cursor % 4) % 4)?;
        Some((start, length))
    }
}
fn header(data: &[u8]) -> Option<Header> {
    let mut r = Reader { data, cursor: 0 };
    if r.int()? as u32 != 0xa12e810d {
        return None;
    }
    let (format_offset, format_len) = r.field()?;
    r.int()?;
    if r.int()? <= 0 {
        return None;
    }
    let delta = usize::try_from(r.int()?).ok()?;
    let (endpoint_offset, endpoint_len) = r.field()?;
    let rotation = r.int()?;
    r.int()?;
    let offset = r.cursor.checked_add(delta)?;
    let size = data.len().checked_sub(offset)?;
    (size > 0).then_some(Header {
        format_offset,
        format_len,
        endpoint_offset,
        endpoint_len,
        rotation,
        offset,
        size,
    })
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_part_header(src: *const u8, len: usize, out: *mut Header) -> bool {
    if src.is_null() || out.is_null() || len > isize::MAX as usize {
        return false;
    }
    // Caller borrows len readable bytes and a separate output record.
    let Some(value) = header(unsafe { slice::from_raw_parts(src, len) }) else {
        return false;
    };
    unsafe { out.write(value) }
    true
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_host_samples(us: i64) -> i64 {
    us.div_euclid(125) * 6 + (us.rem_euclid(125) * 6) / 125
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_play_cursor(us: i64, has: bool, cursor: i64, tolerance: u64) -> i64 {
    let now = tgc_host_samples(us);
    if !has || now.abs_diff(cursor) > tolerance {
        now
    } else {
        cursor
    }
}
#[repr(C)]
#[derive(Default)]
pub struct Play {
    timestamp_ms: i64,
    start_us: i64,
    offset_ms: i32,
    start: i64,
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_active_play(
    plays: *const Play,
    count: usize,
    at: i64,
    next: *mut i64,
) -> i32 {
    if count > 16 || plays.is_null() {
        return -1;
    }
    // C++ owns the stack array until this call returns. Later entries win ties.
    let items = unsafe { slice::from_raw_parts(plays, count) };
    let (mut found, mut start, mut after) = (-1, i64::MIN, i64::MAX);
    for (i, p) in items.iter().enumerate() {
        if p.start > at {
            after = after.min(p.start)
        } else if p.start >= start {
            found = i as i32;
            start = p.start
        }
    }
    if !next.is_null() {
        unsafe { next.write(after) }
    }
    found
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_interleave(mono: *const i16, out: *mut i16, channels: usize) -> bool {
    if mono.is_null() || out.is_null() || !(1..=8).contains(&channels) {
        return false;
    }
    // Disjoint buffers hold one 10 ms block at 48 kHz.
    let (input, dest) = unsafe {
        (
            slice::from_raw_parts(mono, 480),
            slice::from_raw_parts_mut(out, 480 * channels),
        )
    };
    match channels {
        1 => dest.copy_from_slice(input),
        2 => {
            for (f, &s) in dest.chunks_exact_mut(2).zip(input) {
                f.copy_from_slice(&[s, s]);
            }
        }
        _ => {
            for (f, &s) in dest.chunks_exact_mut(channels).zip(input) {
                f.fill(s);
            }
        }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn header_and_partial() {
        let mut b = vec![
            13, 129, 46, 161, 3, 109, 112, 52, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 120, 0, 0,
            90, 0, 0, 0, 0, 0, 0, 0, 255,
        ];
        for i in 0..b.len() {
            assert!(header(&b[..i]).is_none());
        }
        let h = header(&b).unwrap();
        assert_eq!((h.offset, h.size, h.rotation), (32, 1, 90));
        b[0] = 0;
        assert!(header(&b).is_none());
    }
    #[test]
    fn clock_and_drift() {
        for x in [i64::MIN, -1001, -1, 0, 1, 125, 99999, i64::MAX] {
            assert_eq!(
                i128::from(tgc_host_samples(x)),
                (i128::from(x) * 48).div_euclid(1000)
            )
        }
        assert_eq!(tgc_play_cursor(1000, true, 50, 2), 50);
        assert_eq!(tgc_play_cursor(1000, true, 51, 2), 48);
    }
    #[test]
    fn active_and_next() {
        let p = [5, 3, 5, 11, 9].map(|start| Play {
            start,
            ..Play::default()
        });
        for (at, index, t) in [(0, -1, 3), (4, 1, 5), (5, 2, 9), (11, 3, i64::MAX)] {
            let mut next = 0;
            assert_eq!(
                unsafe { tgc_active_play(p.as_ptr(), p.len(), at, &mut next) },
                index
            );
            assert_eq!(next, t)
        }
    }
    #[test]
    fn duplicate_mono() {
        let input: [i16; 480] = std::array::from_fn(|i| i as i16 - 120);
        let mut out = [0; 3840];
        for n in 1..=8 {
            assert!(unsafe { tgc_interleave(input.as_ptr(), out.as_mut_ptr(), n) });
            for i in 0..480 * n {
                assert_eq!(out[i], input[i / n]);
            }
        }
    }
}
