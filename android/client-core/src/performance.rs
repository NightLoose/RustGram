// SPDX-License-Identifier: GPL-2.0-or-later
//! Geometry for the optional square gallery cache and the passive frame monitor.
//! Zero indicates the normal Android path. All dimensions are physical pixels.
use std::slice;

fn dimensions(w: i32, h: i32, target: i32) -> bool {
    (1..=65535).contains(&w) && (1..=65535).contains(&h) && (1..=2048).contains(&target)
}

// Choose the native decoder's power-of-two sample before allocating. Preserve
// the short edge where possible. Bound intermediate pixels even on panoramas.
#[unsafe(no_mangle)]
pub extern "C" fn tgc_tile_sample(w: i32, h: i32, target: i32) -> i32 {
    if !dimensions(w, h, target) {
        return 0;
    }
    let (w, h, target) = (w as u64, h as u64, target as u64);
    let budget = (target * target * 8).clamp(262144, 8388608);
    let mut sample = 1;
    while w.min(h) >= target * sample * 2 || w.div_ceil(sample) * h.div_ceil(sample) > budget {
        sample *= 2;
    }
    sample as i32
}

// Packed as source x, y, source edge, destination edge (16 bits each).
// The receiver already center-crops. Store only those pixels in its private
// cache. Skip a second allocation for small savings and never upscale.
#[unsafe(no_mangle)]
pub extern "C" fn tgc_tile_rect(w: i32, h: i32, target: i32) -> u64 {
    if !dimensions(w, h, target) {
        return 0;
    }
    let (w, h) = (w as u64, h as u64);
    let edge = w.min(h);
    let dest = edge.min(target as u64);
    if 8 * dest * dest >= 7 * w * h {
        return 0;
    }
    (((w - edge) / 2) << 48) | (((h - edge) / 2) << 32) | (edge << 16) | dest
}

// Millisecond histogram, nearest-rank p95. Bucket 250 means 250 ms or more.
// FPS uses elapsed time, not the inverse of frame duration. One call per sample.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_frame_stats(bins: *const i32, len: u32, elapsed_ms: i64) -> u64 {
    if bins.is_null() || len != 251 || !(100..=60000).contains(&elapsed_ms) {
        return 0;
    }
    // SAFETY: JNI copies exactly 251 jint into a local array for this call.
    let bins = unsafe { slice::from_raw_parts(bins, len as usize) };
    if bins.iter().any(|&n| n < 0) {
        return 0;
    }
    let count: u64 = bins.iter().map(|&n| n as u64).sum();
    if count == 0 || count > 100000 {
        return 0;
    }
    let elapsed = elapsed_ms as u64;
    let fps = (count * 1000 + elapsed / 2) / elapsed;
    let mut rank = (count * 95).div_ceil(100);
    for (i, &n) in bins.iter().enumerate() {
        if n as u64 >= rank {
            return (fps << 32) | i as u64;
        }
        rank -= n as u64;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_upscale_and_fallback() {
        assert_eq!(tgc_tile_rect(320, 320, 400), 0);
        assert_eq!(tgc_tile_rect(321, 320, 319), 0);
        assert_eq!(tgc_tile_rect(320, 180, 400), (70 << 48) | (180 << 16) | 180);
        for (w, h, s) in [
            (0, 100, 13),
            (1, 1, -1),
            (-1, 1, 1),
            (1, 1, 2049),
            (65536, 200, 128),
        ] {
            assert_eq!(tgc_tile_sample(w, h, s), 0);
            assert_eq!(tgc_tile_rect(w, h, s), 0);
        }
    }
    #[test]
    fn crop_inside_source() {
        for w in [1, 31, 127, 240, 321, 1920, 65535] {
            for h in [2, 51, 129, 240, 480, 1080, 65535] {
                for t in [32, 127, 240, 512, 2048] {
                    let a = tgc_tile_rect(w, h, t);
                    if a == 0 {
                        continue;
                    }
                    let (x, y, e, d) = (
                        (a >> 48) as i32,
                        ((a >> 32) & 65535) as i32,
                        ((a >> 16) & 65535) as i32,
                        (a & 65535) as i32,
                    );
                    assert!(x + e <= w && y + e <= h && e == w.min(h));
                    assert!((w - e - 2 * x).abs() <= 1 && (h - e - 2 * y).abs() <= 1);
                    assert!(d > 0 && d <= e && d <= t);
                }
            }
        }
    }
    #[test]
    fn cap_intermediate_size() {
        assert_eq!(tgc_tile_sample(1920, 1080, 360), 2);
        assert_eq!(tgc_tile_sample(640, 640, 320), 2);
        assert_eq!(tgc_tile_sample(320, 160, 300), 1);
        for w in [64, 320, 4096, 65535] {
            for h in [64, 240, 32768, 65535] {
                for t in [1, 128, 250, 2048] {
                    let s = tgc_tile_sample(w, h, t) as u64;
                    assert!(s.is_power_of_two());
                    assert!(
                        (w as u64).div_ceil(s) * (h as u64).div_ceil(s)
                            <= (8 * t * t).clamp(262144, 8388608) as u64
                    );
                }
            }
        }
    }
    #[test]
    fn frames_and_rank() {
        let mut bins = [0; 251];
        let calc = |a: &[i32; 251], ms| unsafe { tgc_frame_stats(a.as_ptr(), 251, ms) };
        assert_eq!(calc(&bins, 1000), 0);
        bins[8] = 114;
        bins[250] = 6;
        assert_eq!(calc(&bins, 1000), (120 << 32) | 8);
        bins[8] -= 1;
        assert_eq!(calc(&bins, 2000), (60 << 32) | 250);
        assert_eq!(calc(&bins, 0), 0);
        bins[1] = -1;
        assert_eq!(calc(&bins, 1000), 0);
    }
}
