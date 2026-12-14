// SPDX-License-Identifier: GPL-2.0-or-later
//! Port of voip/GroupBroadcastCoordinator.cpp. No WebRTC pointers in Rust.
//! Events are returned to the scheduler so callbacks can safely re-enter C++
//! after the exclusive Rust borrow has ended.
use std::cmp::{max, min};

const NONE: u8 = 0;
const RTC: u8 = 1;
const BROADCAST: u8 = 2;
const START: u8 = 1;
const STOP: u8 = 2;
const REPORT: u8 = 4;
const ONLINE: u8 = 8;
const HANDOFF: u8 = 16;

#[repr(C)]
pub struct Call {
    mode: u8,
    reported_mode: u8,
    reported_state: u8,
    playing: bool,
    kept: bool,
    broadcast_up: bool,
    rtc_up: bool,
}

impl Call {
    fn connectivity_changed(&mut self) -> u8 {
        let state = match self.mode {
            BROADCAST if self.broadcast_up => ONLINE,
            BROADCAST => 0,
            _ if self.kept && self.broadcast_up => ONLINE | HANDOFF,
            RTC if self.rtc_up => ONLINE,
            _ => 0,
        };
        if state == self.reported_state {
            return 0;
        }
        self.reported_state = state;
        self.reported_mode = self.mode;
        state | REPORT
    }

    fn stop_stream(&mut self) -> u8 {
        if std::mem::take(&mut self.playing) {
            STOP
        } else {
            0
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_call_init() -> Call {
    Call {
        mode: NONE,
        reported_mode: RTC,
        reported_state: 0,
        playing: false,
        kept: false,
        broadcast_up: false,
        rtc_up: false,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_call_mode(s: &mut Call, mode: u8, keep: bool) -> u8 {
    if mode > BROADCAST || (mode == s.mode && mode != NONE) {
        return 0;
    }
    let mut actions = 0;
    if s.mode == BROADCAST {
        if keep {
            s.kept = true
        } else {
            actions |= s.stop_stream()
        }
    }
    s.mode = mode;
    if mode == BROADCAST {
        s.broadcast_up = false;
        if !s.playing {
            s.playing = true;
            actions |= START;
        }
    }
    // A mode change repeats the last report. Only a tick or a connectivity
    // change computes a new one, as in the original call engine.
    if mode != s.reported_mode {
        s.reported_mode = mode;
        actions |= REPORT | s.reported_state;
    }
    actions
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_call_tick(s: &mut Call) -> u8 {
    if (s.mode == BROADCAST || s.kept) && !s.broadcast_up {
        s.broadcast_up = true;
        return s.connectivity_changed();
    }
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_call_rtc(s: &mut Call, up: bool) -> u8 {
    if up == s.rtc_up {
        return 0;
    }
    s.rtc_up = up;
    let action = if std::mem::take(&mut s.kept) {
        s.stop_stream()
    } else {
        0
    };
    action | s.connectivity_changed()
}

/// Choose a block-aligned screen size without stepping through individual
/// pixels. Prefer an exact ratio in the 800..=1000 window, then the original
/// 970px fit. Never produce a zero-sized frame during screen rotation.
#[unsafe(no_mangle)]
pub extern "C" fn tgc_screen(w: i32, h: i32) -> u64 {
    let (w, h) = if w <= 0 || h <= 0 {
        (1280, 720)
    } else {
        (w as u64, h as u64)
    };
    let (mut a, mut b) = (max(w, h), min(w, h));
    while b != 0 {
        (a, b) = (b, a % b)
    }
    let unit = max(w, h) / a;
    let scale = min(a, 1000 / unit) / 16 * 16;
    let (x, y) = if unit > 1 && unit <= 100 && scale * unit >= 800 {
        (w / a * scale, h / a * scale)
    } else {
        let fit = |v: u64| (v * 970).div_ceil(max(w, h) * 16) * 16;
        (fit(w), fit(h))
    };
    (x << 32) | y
}

/// Threshold includes five degrees of hysteresis to avoid flickering.
#[unsafe(no_mangle)]
pub extern "C" fn tgc_orientation(angle: i32, previous: i32) -> i32 {
    if !(0..360).contains(&angle) {
        return previous;
    }
    let d = angle.abs_diff(previous);
    if (0..360).contains(&previous) && d.min(360 - d) < 50 {
        previous
    } else {
        ((angle + 45) / 90 * 90) % 360
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen_sizes_are_positive_aligned_and_symmetric() {
        for w in [1, 17, 720, 1080, 1440, 1920, 2560, i32::MAX] {
            for h in [1, 480, 1080, 1920, 2400, 3200, i32::MAX] {
                let v = tgc_screen(w, h);
                assert_eq!(v.rotate_left(32), tgc_screen(h, w));
                for dim in [v >> 32, v & 0xffffffff] {
                    assert!((16..=1000).contains(&dim));
                    assert_eq!(dim % 16, 0);
                }
            }
        }
        assert_eq!(tgc_screen(1080, 1920), (560 << 32) | 976);
        assert_eq!(tgc_screen(1080, 2400), (432 << 32) | 960);
        assert_ne!(tgc_screen(0, 0), 0);
    }
    #[test]
    fn rotation_wraps_at_north() {
        assert_eq!(tgc_orientation(311, 0), 0);
        assert_eq!(tgc_orientation(310, 0), 270);
        assert_eq!(tgc_orientation(49, 0), 0);
        assert_eq!(tgc_orientation(50, 0), 90);
        assert_eq!(tgc_orientation(-1, 180), 180);
        assert_eq!(tgc_orientation(341, -1), 0);
    }
    #[test]
    fn listener_to_speaker() {
        let mut s = tgc_call_init();
        assert_eq!(tgc_call_mode(&mut s, BROADCAST, false), START | REPORT);
        assert_eq!(tgc_call_tick(&mut s), REPORT | ONLINE);
        assert_eq!(tgc_call_mode(&mut s, RTC, true), REPORT | ONLINE);
        assert_eq!(tgc_call_rtc(&mut s, true), STOP);
        assert_eq!(tgc_call_rtc(&mut s, false), REPORT);
    }
}
