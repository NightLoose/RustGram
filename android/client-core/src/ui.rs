// SPDX-License-Identifier: GPL-2.0-or-later
//! Port of MessagesController's main and filter sorts, and RLottieDrawable's
//! frame transitions. The platform supplies immutable keys once per batch.
use std::cmp::Reverse;
use std::slice;

fn order_in_place(keys: &[i64], filter: bool, indices: &mut [i32]) {
    for (i, index) in indices.iter_mut().enumerate() {
        *index = i as i32;
    }
    // First field is folder:2 | pinned:1. Second field is rank for pinned
    // rows, latest message/draft date for all others. Preserve order on ties.
    let key_for = |&i: &i32| {
        let p = i as usize * 2;
        let (flags, rank) = (keys[p], keys[p + 1]);
        let key = if filter && flags & 1 != 0 {
            rank
        } else {
            !rank
        };
        (Reverse(flags), key, i)
    };
    // Lists are commonly already sorted after an unrelated update.
    if !indices.is_sorted_by_key(key_for) {
        indices.sort_unstable_by_key(key_for);
    }
}

#[cfg(test)]
fn order(keys: &[i64], filter: bool) -> Vec<i32> {
    let mut out = vec![0; keys.len() / 2];
    order_in_place(keys, filter, &mut out);
    out
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_dialog_order(
    keys: *const i64,
    rows: u32,
    filter: bool,
    out: *mut i32,
) -> bool {
    if rows == 0 {
        return true;
    }
    if keys.is_null()
        || out.is_null()
        || rows as usize > isize::MAX as usize / 16
        || rows > i32::MAX as u32
    {
        return false;
    }
    // SAFETY: Bridge allocated a disjoint output and checked the array length.
    let keys = unsafe { slice::from_raw_parts(keys, rows as usize * 2) };
    let output = unsafe { slice::from_raw_parts_mut(out, rows as usize) };
    order_in_place(keys, filter, output);
    true
}

const LAST: u64 = 1 << 32;
const NOTIFY: u64 = 1 << 33;
const COUNT: u64 = 1 << 34;
const RESTART: u64 = 1 << 35;
const DECREMENT: u64 = 1 << 36;

/// Low 32 bits are the next frame, high bits request Android-side effects.
/// A custom end is exclusive going forward, inclusive in reverse.
#[unsafe(no_mangle)]
pub extern "C" fn tgc_frame(
    frame: i32,
    count: i32,
    custom: i32,
    directed: bool,
    limited: bool,
    repeat: i32,
) -> u64 {
    let step = if limited { 2 } else { 1 };
    let cur = frame.max(0);
    let next = cur.saturating_add(step);
    let end = if custom >= 0 { custom } else { count };
    let done = cur as u64 | LAST | NOTIFY;
    if custom >= 0 && directed {
        if cur > custom && cur - step >= custom {
            return (cur - step) as u64;
        }
        if next < custom {
            return next as u64;
        }
        return done;
    }
    if next < end {
        if repeat == 3 {
            cur as u64 | LAST | COUNT
        } else {
            next as u64
        }
    } else {
        match repeat {
            1 => RESTART | DECREMENT,
            2 => RESTART | LAST | COUNT,
            _ => done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_pins_drafts_and_ties() {
        let keys = [0, 5, 1, 4, 2, 0, 1, 1, 0, 7, 0, 7, 3, 1];
        assert_eq!(order(&keys, false), [6, 2, 1, 3, 4, 5, 0]);
        assert_eq!(order(&keys, true), [6, 2, 3, 1, 4, 5, 0]);
    }
    #[test]
    fn ranks_never_overflow() {
        let keys = [1, i64::MIN, 1, i64::MAX, 0, i64::MAX];
        assert_eq!(order(&keys, false), [1, 0, 2]);
        assert_eq!(order(&keys, true), [0, 1, 2]);
    }
    #[test]
    fn repeats_and_stop_actions() {
        assert_eq!(tgc_frame(4, 5, -1, false, false, 0), 4 | LAST | NOTIFY);
        assert_eq!(tgc_frame(4, 5, -1, false, false, 1), RESTART | DECREMENT);
        assert_eq!(tgc_frame(4, 5, -1, false, false, 2), RESTART | LAST | COUNT);
        assert_eq!(tgc_frame(2, 5, -1, false, false, 3), 2 | LAST | COUNT);
    }
    #[test]
    fn directed_limited_frames() {
        assert_eq!(tgc_frame(8, 10, 6, true, true, 0), 6);
        assert_eq!(tgc_frame(7, 10, 6, true, true, 0), 7 | LAST | NOTIFY);
        assert_eq!(tgc_frame(3, 10, 6, true, true, 0), 5);
        assert_eq!(tgc_frame(4, 10, 6, true, true, 0), 4 | LAST | NOTIFY);
    }
}
