// SPDX-License-Identifier: GPL-2.0-or-later
//! Bulk file scheduling. Telegram still owns downloads, the current user's
//! entitlements, the server configuration and the actual request lifecycle.
const FORCE_SMALL: u32 = 1;
const STORY: u32 = 2;
const STREAM: u32 = 4;
const EXPERIMENT: u32 = 8;
const ELIGIBLE: u32 = 16;
const PREMIUM: u32 = 32;
const KIB: u32 = 1024;
const MIB: u32 = 1024 * KIB;

// Re-evaluate the window without changing part boundaries on resume.
// Low word = bytes/part. Upper word = requests:16, lanes:8, budget flag:1.
#[unsafe(no_mangle)]
pub extern "C" fn tgc_download_plan(
    total: i64,
    flags: u32,
    existing: u32,
    premium_lanes: u32,
) -> u64 {
    let experimental = flags & EXPERIMENT != 0;
    let premium = flags & PREMIUM != 0;
    let regular = flags & (FORCE_SMALL | STORY | STREAM) == 0;
    let big = total >= 10 * i64::from(MIB);
    let (mut chunk, mut requests) = if flags & FORCE_SMALL != 0 {
        (32 * KIB, 4)
    } else if flags & STORY != 0 {
        (128 * KIB, 8)
    } else if flags & STREAM != 0 {
        (128 * KIB, 4)
    } else {
        let large = if experimental { 512 * KIB } else { 128 * KIB };
        (
            if big { large } else { 32 * KIB },
            if experimental { 8 } else { 4 },
        )
    };
    if existing != 0 {
        if ![32 * KIB, 128 * KIB, 512 * KIB].contains(&existing) {
            return 0;
        }
        chunk = existing;
    }
    let budget = regular && total > 0 && flags & ELIGIBLE != 0;
    let mut lanes = 2;
    if budget {
        requests = (if premium { 16 } else { 2 }) * MIB / chunk;
        if premium && premium_lanes.is_power_of_two() && premium_lanes <= 128 {
            lanes = premium_lanes;
        }
    }
    u64::from(chunk)
        | (u64::from(requests) << 32)
        | (u64::from(lanes) << 48)
        | (u64::from(budget) << 56)
}

const HIGH: i32 = 1 << 20;
const IS_STORY: u64 = 1 << 32;
const FINISHING: u64 = 1 << 33;
const STARTED: u64 = 1 << 34;
const SAME_PARENT: u64 = 1 << 35;
const KEEP: u64 = 0;
const START: u64 = 1;
const PAUSE: u64 = 2;

// Input low word is signed priority, upper bits carry per-operation state.
// Each row is consumed once, then replaced by an action. No retained jobjects.
fn schedule(rows: &mut [u64], max: i32, large: bool, visible: bool, fast: bool) {
    let mut limit = max.max(0) as usize;
    let mut paused = false;
    let mut prev_story = false;
    let mut last_priority = 0;
    for (i, row) in rows.iter_mut().enumerate() {
        let flags = *row;
        let priority = flags as i32;
        let excluded = visible && i != 0 && !(fast && flags & SAME_PARENT != 0);
        let stop = if flags & STARTED != 0 { PAUSE } else { KEEP };
        let previous_high = prev_story;
        prev_story = large && flags & IS_STORY != 0 && priority >= HIGH;
        if excluded {
            *row = stop;
            continue;
        }
        if i > 0 && ((previous_high && priority <= 0) || (last_priority > 0 && priority == 0)) {
            paused = true;
        }
        if flags & FINISHING != 0 {
            limit = limit.saturating_add(1);
            *row = KEEP;
        } else {
            *row = if !paused && i < limit { START } else { stop };
            last_priority = priority;
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_schedule(
    rows: *mut u64,
    n: u32,
    max: i32,
    large: bool,
    visible: bool,
    fast: bool,
) -> bool {
    if n == 0 {
        return true;
    }
    if rows.is_null() || n as usize > isize::MAX as usize / 8 {
        return false;
    }
    // SAFETY: the JNI adapter borrows a unique long[] and bounds n by its length.
    schedule(
        unsafe { std::slice::from_raw_parts_mut(rows, n as usize) },
        max,
        large,
        visible,
        fast,
    );
    true
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_bandwidth(previous: f64, age_ms: i64, bits: i64, ms: i64) -> f64 {
    if bits <= 0 || ms <= 0 {
        return previous;
    }
    let sample = bits as f64 * 1000. / ms as f64;
    if !(0..=60_000).contains(&age_ms) || !previous.is_finite() || previous <= 0. {
        sample
    } else {
        previous * 0.7 + sample * 0.3
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn download_windows_and_boundaries() {
        for f in 0..64 {
            for size in [-1, 0, 1, 10 * 1024 * 1024 - 1, 10 * 1024 * 1024, i64::MAX] {
                let p = tgc_download_plan(size, f, 0, 4);
                let chunk = p as u32;
                let n = (p >> 32) as u16;
                let budget = p >> 56 == 1;
                assert_eq!(budget, f & 7 == 0 && f & 16 != 0 && size > 0);
                if budget {
                    assert_eq!(
                        u32::from(n) * chunk,
                        if f & 32 != 0 { 16 * MIB } else { 2 * MIB }
                    );
                }
                if f & 1 != 0 {
                    assert_eq!((chunk, n), (32768, 4));
                } else if f & 2 != 0 {
                    assert_eq!((chunk, n), (131072, 8));
                } else if f & 4 != 0 {
                    assert_eq!((chunk, n), (131072, 4));
                } else if size < 10 * 1024 * 1024 {
                    assert_eq!(chunk, 32768);
                } else if f & 8 != 0 {
                    assert_eq!(chunk, 524288);
                } else {
                    assert_eq!(chunk, 131072);
                }
            }
        }
        assert_eq!(tgc_download_plan(100, 16, 128 * KIB, 4) as u32, 128 * KIB);
        assert_eq!(tgc_download_plan(100, 16, 123, 4), 0);
    }
    #[test]
    fn visible_story_does_not_starve_its_own_prefetch_on_fast_network() {
        let mut a = [
            IS_STORY | HIGH as u64,
            STARTED | 3,
            SAME_PARENT | 2,
            STARTED,
        ];
        let mut b = a;
        schedule(&mut a, 4, true, true, true);
        schedule(&mut b, 4, true, true, false);
        assert_eq!(a, [START, PAUSE, START, PAUSE]);
        assert_eq!(b, [START, PAUSE, KEEP, PAUSE]);
    }
    #[test]
    fn priority_and_finishing_slots() {
        let mut a = [FINISHING | 5, 4, 3, STARTED, STARTED];
        schedule(&mut a, 2, false, false, false);
        assert_eq!(a, [KEEP, START, START, PAUSE, PAUSE]);
        let mut b = [10, STARTED, 0];
        schedule(&mut b, 8, false, false, false);
        assert_eq!(b, [START, PAUSE, KEEP]);
    }
    #[test]
    fn estimator_restarts_after_expiry() {
        assert_eq!(tgc_bandwidth(2e6, 60_000, 4000, 1), 2.6e6);
        assert_eq!(tgc_bandwidth(2e6, 60_001, 4000, 1), 4e6);
        assert_eq!(tgc_bandwidth(3e6, 0, 0, 1), 3e6);
        assert_eq!(tgc_bandwidth(3e6, 1, 20, 0), 3e6);
    }
}
