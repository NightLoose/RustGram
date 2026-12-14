// SPDX-License-Identifier: GPL-2.0-or-later
//! Audio metering for broadcast calls and packed voice-message waveforms.
//! Meter runs on the media thread. No allocation, locks or JNI per sample.
use std::slice;

#[repr(C)]
#[derive(Default)]
pub struct Meter {
    history: [f32; 8],
    peak: f32,
    level: f32,
    frames: u32,
    since_vad: u32,
    voice: bool,
}
impl Meter {
    fn push(&mut self, samples: &[f32], detect: impl FnOnce() -> f32) -> bool {
        let peak = samples.iter().fold(0.0_f32, |p, x| p.max(x.abs()));
        self.since_vad = self.since_vad.saturating_add(samples.len() as u32);
        if self.since_vad >= 400 {
            self.since_vad = 0;
            self.history.rotate_left(1);
            self.history[7] = if peak > 0.01 { detect() } else { 0.0 };
            self.voice = self.history.iter().sum::<f32>() / 8.0 > 0.8;
        }
        self.peak = self.peak.max(peak);
        self.frames = self.frames.saturating_add(samples.len() as u32);
        if self.frames >= 4400 {
            self.level = self.peak / 8000.0;
            self.peak = 0.0;
            self.frames = 0;
        }
        self.voice
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_levels(
    m: &mut Meter,
    samples: *const f32,
    n: u32,
    detector: *mut std::ffi::c_void,
    analyze: extern "C" fn(*mut std::ffi::c_void) -> f32,
) -> bool {
    if samples.is_null() || n as usize > isize::MAX as usize / 4 {
        return false;
    }
    // SAFETY: WebRTC lends one immutable mono channel for the duration of this call.
    let samples = unsafe { slice::from_raw_parts(samples, n as usize) };
    m.push(samples, || analyze(detector))
}

// The Android renderer uses a packed 5-bit amplitude and a 7dp maximum.
// For samples spanning two bytes the trailing fragment occupies low bits.
fn heights(bytes: &[u8], out: &mut [f32]) {
    let count = (bytes.len() as u64) * 8 / 5;
    let bars = out.len() as u64;
    if count == 0 {
        out.fill(0.0);
        return;
    }
    let mut at = 0u64;
    for bar in out {
        // Integer stepping prevents accumulated floating point error and
        // does a fixed amount of work per bar, even for an enormous view.
        let bit = (at / bars) * 5;
        let byte = (bit / 8) as usize;
        let shift = bit % 8;
        let first = bytes[byte] >> shift;
        let value = if shift <= 3 {
            first & 31
        } else {
            let tail = shift - 3;
            (first << tail) | (bytes[byte + 1] & ((1 << tail) - 1))
        };
        *bar = 7.0 * f32::from(value) / 31.0;
        at += count;
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_waveform(
    data: *const u8,
    bytes: u32,
    output: *mut f32,
    bars: u32,
) -> bool {
    if output.is_null()
        || bars as usize > isize::MAX as usize / 4
        || bytes as usize > isize::MAX as usize
        || u64::from(bytes) * u64::from(bars) > u64::MAX / 2
    {
        return false;
    }
    let input = if bytes == 0 {
        &[][..]
    } else if data.is_null() {
        return false;
    } else {
        unsafe { slice::from_raw_parts(data, bytes as usize) }
    };
    // SAFETY: disjoint arrays from the JNI bridge, borrowed for this call.
    let out = unsafe { slice::from_raw_parts_mut(output, bars as usize) };
    heights(input, out);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_skips_vad_and_peak_is_held() {
        let mut m = Meter::default();
        for _ in 0..6 {
            assert!(!m.push(&[8000.0; 480], || 1.0));
        }
        assert!(m.push(&[1.0; 480], || 1.0));
        assert_eq!(m.level, 0.0);
        for _ in 0..3 {
            m.push(&[0.0; 480], || panic!("called VAD on silence"));
        }
        assert!(!m.voice);
        assert_eq!(m.level, 1.0);
        for _ in 0..10 {
            m.push(&[-4000.0; 480], || 0.0);
        }
        assert_eq!(m.level, 0.5);
    }
    #[test]
    fn waveform_all_bit_alignments() {
        let mut out = [0.0; 8];
        heights(&[255; 5], &mut out);
        assert_eq!(out, [7.0; 8]);
        heights(&[0x1f, 0], &mut out);
        assert_eq!(out, [7., 7., 7., 0., 0., 0., 0., 0.]);
        heights(&[], &mut out);
        assert_eq!(out, [0.; 8]);
    }
}
