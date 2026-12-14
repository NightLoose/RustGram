// SPDX-License-Identifier: GPL-2.0-or-later
//! FileLoadOperation. A snapshot is an ordered union of half-open missing
//! ranges. Bytes, offsets, and CDN chunk indexes are all nonnegative i64.
type Span = [i64; 2];

fn normalize_in_place(spans: &mut [Span], size: i64) -> Option<usize> {
    if size < 0 || spans.iter().any(|&[a, b]| a < 0 || b <= a || b > size) {
        return None;
    }
    spans.sort_unstable();
    let mut count = 0;
    for i in 0..spans.len() {
        let [a, b] = spans[i];
        if count > 0 && spans[count - 1][1] >= a {
            spans[count - 1][1] = spans[count - 1][1].max(b);
        } else {
            spans[count] = [a, b];
            count += 1;
        }
    }
    Some(count)
}

// Only restoration accepts out-of-order input. All subsequent operations
// preserve strict ordering and non-adjacency, including duplicate retries.
fn change_into(spans: &[Span], [a, b]: Span, missing: bool, out: &mut [Span]) -> usize {
    if a < 0 || b <= a {
        out[..spans.len()].copy_from_slice(spans);
        return spans.len();
    }
    // The sorted, disjoint prefix and suffix can each be copied as one block.
    let lo = spans.partition_point(|s| if missing { s[1] < a } else { s[1] <= a });
    let hi = lo + spans[lo..].partition_point(|s| if missing { s[0] <= b } else { s[0] < b });
    out[..lo].copy_from_slice(&spans[..lo]);
    let mut n = lo;
    if missing {
        out[n] = if lo == hi {
            [a, b]
        } else {
            [a.min(spans[lo][0]), b.max(spans[hi - 1][1])]
        };
        n += 1;
    } else if hi > lo {
        if spans[lo][0] < a {
            out[n] = [spans[lo][0], a];
            n += 1;
        }
        if spans[hi - 1][1] > b {
            out[n] = [b, spans[hi - 1][1]];
            n += 1;
        }
    }
    let end = n + spans.len() - hi;
    out[n..end].copy_from_slice(&spans[hi..]);
    end
}

#[cfg(test)]
fn normalize(mut spans: Vec<Span>, size: i64) -> Option<Vec<Span>> {
    let n = normalize_in_place(&mut spans, size)?;
    spans.truncate(n);
    Some(spans)
}
#[cfg(test)]
fn change(spans: &[Span], range: Span, missing: bool) -> Vec<Span> {
    let mut out = vec![[0, 0]; spans.len() + 1];
    let n = change_into(spans, range, missing, &mut out);
    out.truncate(n);
    out
}

fn next(spans: &[Span], offset: i64) -> i64 {
    let i = spans.partition_point(|s| s[1] <= offset);
    if let Some(s) = spans.get(i) {
        s[0].max(offset)
    } else {
        spans.first().map_or(-1, |s| s[0])
    }
}

fn available(spans: &[Span], offset: i64, end: i64) -> i64 {
    if offset < 0 || end <= offset {
        return 0;
    }
    let i = spans.partition_point(|s| s[1] <= offset);
    let limit = spans.get(i).map_or(end, |s| s[0].min(end));
    (limit - offset).max(0)
}

fn downloaded(spans: &[Span], size: i64) -> i64 {
    spans
        .iter()
        .fold(size, |left, [x, y]| {
            left.saturating_sub(y.saturating_sub(*x))
        })
        .max(0)
}

// SAFETY: bridge.cpp checks even lengths and lends aligned pairs during the
// call. The result buffer has space for one extra interval after a split.
unsafe fn pairs<'a>(input: *const i64, count: u32) -> Option<&'a [Span]> {
    if count == 0 {
        return Some(&[]);
    }
    if input.is_null() || count as usize > isize::MAX as usize / 16 - 1 {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts(input.cast(), count as usize) })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_ranges_change(
    input: *const i64,
    count: u32,
    op: i32,
    a: i64,
    b: i64,
    output: *mut i64,
) -> i32 {
    let Some(spans) = (unsafe { pairs(input, count) }) else {
        return -1;
    };
    if output.is_null() {
        return -1;
    }
    // SAFETY: the adapter allocates a separate initialized vector with space for a split.
    let out = unsafe { std::slice::from_raw_parts_mut(output.cast::<Span>(), spans.len() + 1) };
    match op {
        0 | 1 => change_into(spans, [a, b], op == 1, out) as i32,
        2 => {
            let target = &mut out[..spans.len()];
            target.copy_from_slice(spans);
            normalize_in_place(target, b).map_or(-1, |n| n as i32)
        }
        _ => -1,
    }
}

// Android .pt files have a big-endian count and pairs of 64-bit offsets.
// The caller reads the advertised body once, ignoring obsolete trailing bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_restore_parts(
    input: *const u8,
    length: u32,
    size: i64,
    disk: i64,
    out: *mut i64,
) -> i32 {
    if length % 16 != 0 || length > 16 * 1_048_576 || disk < 0 || disk > size {
        return -1;
    }
    if length == 0 {
        return if disk == size { 0 } else { -1 };
    }
    if input.is_null() || out.is_null() {
        return -1;
    }
    let raw = unsafe { std::slice::from_raw_parts(input, length as usize) };
    let result = unsafe { std::slice::from_raw_parts_mut(out.cast::<Span>(), raw.len() / 16) };
    for (slot, chunk) in result
        .as_flattened_mut()
        .iter_mut()
        .zip(raw.chunks_exact(8))
    {
        let mut buf = [0; 8];
        buf.copy_from_slice(chunk);
        *slot = i64::from_be_bytes(buf);
    }
    let Some(count) = normalize_in_place(result, size) else {
        return -1;
    };
    if disk < size && (count == 0 || result[count - 1][1] != size || result[count - 1][0] > disk) {
        return -1;
    }
    count as i32
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_write_parts(input: *const i64, count: u32, out: *mut u8) -> bool {
    if out.is_null() || count > 1_048_576 {
        return false;
    }
    let Some(spans) = (unsafe { pairs(input, count) }) else {
        return false;
    };
    let dst = unsafe { std::slice::from_raw_parts_mut(out, 4 + 16 * spans.len()) };
    dst[..4].copy_from_slice(&count.to_be_bytes());
    for (slot, n) in dst[4..].chunks_exact_mut(8).zip(spans.as_flattened()) {
        slot.copy_from_slice(&n.to_be_bytes());
    }
    true
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_ranges_query(
    input: *const i64,
    count: u32,
    op: i32,
    offset: i64,
    size: i64,
) -> i64 {
    let Some(spans) = (unsafe { pairs(input, count) }) else {
        return -1;
    };
    match op {
        0 => next(spans, offset),
        1 => available(spans, offset, size),
        2 => downloaded(spans, size),
        _ => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_retries_and_cross_gap_reads() {
        let a = change(&[[0, 10], [15, 20], [30, 35]], [5, 31], false);
        assert_eq!(a, [[0, 5], [31, 35]]);
        assert_eq!(change(&a, [4, 34], true), [[0, 35]]);
        assert_eq!(change(&a, [5, 31], false), a);
        assert_eq!(next(&a, 12), 31);
        assert_eq!(next(&a, 35), 0);
        assert_eq!(available(&a, 5, 120), 26);
        assert_eq!(available(&a, 31, 120), 0);
        assert_eq!(available(&a, 35, 120), 85);
        assert_eq!(next(&[], 15), -1);
    }
    #[test]
    fn restore_sorted_union_or_reject() {
        assert_eq!(
            normalize(vec![[7, 10], [0, 2], [6, 9], [2, 6]], 10),
            Some(vec![[0, 10]])
        );
        for s in [[-1, 2], [1, 1], [9, 8], [9, 11]] {
            assert_eq!(normalize(vec![s], 10), None)
        }
    }
    #[test]
    fn large_media_offsets() {
        let n = 5_i64 << 30;
        let s = change(&[[0, n]], [0, n - 16], false);
        assert_eq!(downloaded(&s, n), n - 16);
        assert_eq!(next(&s, n - 2), n - 2);
        assert_eq!(available(&s, n - 64, n), 48);
    }
    #[test]
    fn randomized_against_byte_map() {
        let mut spans = vec![[0, 128]];
        let mut missing = [true; 128];
        let mut seed = 1234567u32;
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed as usize
        };
        for _ in 0..5000 {
            let a = random() % 129;
            let b = random() % 129;
            let (a, b) = (a.min(b), a.max(b));
            let add = random() & 128 != 0;
            spans = change(&spans, [a as i64, b as i64], add);
            missing[a..b].fill(add);
            assert!(spans.windows(2).all(|s| s[0][1] < s[1][0]));
            assert_eq!(
                downloaded(&spans, 128),
                missing.iter().filter(|v| !**v).count() as i64
            );
            for offset in [0, a, b, random() % 129, 128] {
                let contiguous = missing[offset..].iter().take_while(|v| !**v).count();
                assert_eq!(available(&spans, offset as i64, 128), contiguous as i64);
                let idx = (offset..128).chain(0..offset).find(|&i| missing[i]);
                assert_eq!(next(&spans, offset as i64), idx.map_or(-1, |i| i as i64));
            }
        }
    }
}
