// SPDX-License-Identifier: GPL-2.0-or-later
//! Voice messages use one hundred 5-bit peaks packed least significant bit first.
//! This file does not decode Opus. The caller supplies successive PCM blocks.
use std::slice;

#[repr(C)]
pub struct Voice {
    step: u64,
    left: u64,
    used: u32,
    peak: u16,
    bins: [u16; 100],
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_voice_init(total: u64) -> Voice {
    // Telegram records the very first sample separately.
    Voice {
        step: (total / 100).max(1),
        left: 1,
        used: 0,
        peak: 0,
        bins: [0; 100],
    }
}

impl Voice {
    fn add(&mut self, mut pcm: &[i16]) {
        while self.used < 100 && !pcm.is_empty() {
            let n = self.left.min(pcm.len() as u64) as usize;
            let (block, rest) = pcm.split_at(n);
            let mut peak = self.peak;
            for &v in block {
                peak = peak.max(v.unsigned_abs());
            }
            self.peak = peak;
            self.left -= n as u64;
            if self.left == 0 {
                self.bins[self.used as usize] = self.peak;
                self.used += 1;
                self.left = self.step;
                self.peak = 0;
            }
            pcm = rest;
        }
    }
    fn finish(&self) -> [u8; 63] {
        let sum: u32 = self.bins.iter().map(|&n| u32::from(n)).sum();
        let scale = ((sum as f32 * 1.8 / 100.) as u32).max(2500);
        let mut out = [0; 63];
        for (i, &sample) in self.bins.iter().enumerate() {
            let bit = i * 5;
            let value = ((u32::from(sample) * 31 / scale).min(31) as u16) << (bit % 8);
            out[bit / 8] |= value as u8;
            if bit % 8 > 3 {
                out[bit / 8 + 1] |= (value >> 8) as u8;
            }
        }
        out
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_voice_add(v: &mut Voice, pcm: *const i16, count: u32) {
    if !pcm.is_null() && count as usize <= isize::MAX as usize / 2 {
        // SAFETY: count is bounded by the JVM array length or op_read's result.
        v.add(unsafe { slice::from_raw_parts(pcm, count as usize) });
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_voice_finish(v: &Voice, out: &mut [u8; 63]) {
    *out = v.finish();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reference(pcm: &[i16]) -> [u8; 63] {
        let mut bins = [0u16; 100];
        let mut peak = 0;
        let step = (pcm.len() / 100).max(1);
        for (i, s) in pcm.iter().enumerate() {
            peak = peak.max(s.unsigned_abs());
            if i % step == 0 && i / step < 100 {
                bins[i / step] = peak;
                peak = 0;
            }
        }
        let sum: u32 = bins.iter().map(|&v| u32::from(v)).sum();
        let peak = ((sum as f32 * 1.8 / 100.) as u32).max(2500);
        let mut out = [0u8; 63];
        for (i, b) in bins.into_iter().enumerate() {
            let val = (u32::from(b) * 31 / peak).min(31);
            for k in 0..5 {
                out[(5 * i + k) / 8] |= (((val >> k) & 1) as u8) << ((5 * i + k) % 8);
            }
        }
        out
    }
    #[test]
    fn voice_across_arbitrary_packet_boundaries() {
        for n in [0, 1, 99, 100, 101, 199, 200, 201, 997, 44100, 48037, 250002] {
            let src: Vec<i16> = (0..n)
                .map(|i| ((i as i64 * 7919 + 32768) as u16) as i16)
                .collect();
            let expected = reference(&src);
            for step in [1, 5, 31, 1024, 4096, 65536] {
                let mut v = tgc_voice_init(n as u64);
                for chunk in src.chunks(step) {
                    v.add(chunk);
                }
                assert_eq!(v.finish(), expected);
            }
        }
    }
    #[test]
    fn two_tracks_and_min_sample() {
        let mut a = tgc_voice_init(100);
        let mut b = tgc_voice_init(100);
        a.add(&[i16::MIN]);
        b.add(&[0; 100]);
        a.add(&[0; 99]);
        assert_eq!(a.finish()[0], 31);
        assert_eq!(b.finish(), [0; 63]);
    }
}
