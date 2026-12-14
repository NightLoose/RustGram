// SPDX-License-Identifier: GPL-2.0-or-later
//! Network policy. The Android network loop owns the timer, the DC address
//! book and the online status. All durations here are explicit seconds or ms.
const GENERIC: u32 = 1;
const DOWNLOAD: u32 = 2;
const UPLOAD: u32 = 4;
const PUSH: u32 = 8;
const TEMP: u32 = 16;
const PROXY: u32 = 32;
const MEDIA: u32 = 64;
const V6: u32 = 1;
const FILES: u32 = 2;
const STATIC: u32 = 16;
const TEMPORARY: u32 = 2048;

#[repr(C)]
pub struct Routes {
    flags: [u32; 4],
    count: u32,
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_routes(kind: u32, prefer_v6: bool, via_proxy: bool) -> Routes {
    let mut routes = Routes {
        flags: [0; 4],
        count: 0,
    };
    let mut add = |flags| {
        routes.flags[routes.count as usize] = flags;
        routes.count += 1;
    };
    if kind == TEMP {
        add(TEMPORARY);
    } else {
        let base = if via_proxy { STATIC } else { 0 };
        for family in [V6, 0] {
            if family == V6 && !prefer_v6 {
                continue;
            }
            if kind & (MEDIA | DOWNLOAD) != 0 {
                add(base | family | FILES);
            }
            add(base | family);
        }
    }
    routes
}

#[repr(C)]
pub struct Cursor {
    address: u32,
    port: u32,
    wrapped: u32,
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_next_address(address: u32, port: u32, count: u32, try_port: bool) -> Cursor {
    if count == 0 || address >= count {
        return Cursor {
            address: 0,
            port: 0,
            wrapped: 1,
        };
    }
    if try_port && port < 3 {
        Cursor {
            address,
            port: port + 1,
            wrapped: 0,
        }
    } else if address + 1 < count {
        Cursor {
            address: address + 1,
            port: 0,
            wrapped: 0,
        }
    } else {
        Cursor {
            address: 0,
            port: 0,
            wrapped: 1,
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_expired(now: i64, last: i64, seconds: i64) -> bool {
    seconds > 0 && now.saturating_sub(last) > seconds.saturating_mul(1000)
}

#[repr(C)]
pub struct Retry {
    kind: u32,
    failures: u32,
    allowance: u32,
    delay_ms: u32,
    timeout_s: u32,
    received: u32,
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_retry_init(kind: u32) -> Retry {
    Retry {
        kind,
        failures: 0,
        allowance: 1,
        delay_ms: 100,
        timeout_s: 4,
        received: 0,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_deadline(r: &Retry, active: bool, next_address: bool, slow: bool) -> u32 {
    match r.kind {
        PROXY => 5,
        PUSH if active => 900,
        PUSH if next_address => 20,
        PUSH => 30,
        UPLOAD if slow => 40,
        UPLOAD => 25,
        DOWNLOAD if active => 25,
        _ if active => r.timeout_s,
        _ if next_address => 8,
        _ => 12,
    }
}
impl Retry {
    fn adaptive(&self) -> bool {
        matches!(self.kind, GENERIC | TEMP | MEDIA)
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_received(r: &mut Retry, n: u32) -> bool {
    r.failures = 0;
    if r.adaptive() {
        r.received = r.received.saturating_add(n);
        if r.received >= 512 * 1024 {
            r.received = 0;
            if r.timeout_s > 4 {
                r.timeout_s -= 2;
                return true;
            }
        }
    }
    false
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_useful(r: &mut Retry) {
    r.delay_ms = 50;
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_lost(
    r: &mut Retry,
    timeout: bool,
    connected: bool,
    data: bool,
    custom: bool,
    force: bool,
) -> bool {
    r.received = 0;
    if r.adaptive() && timeout && connected {
        r.timeout_s = (r.timeout_s + 2).min(16);
    }
    force || (timeout && connected && (!data || custom))
}
#[repr(C)]
pub struct Action {
    next: u32,
    delay_ms: u32,
    wait: u32,
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_retry(
    r: &mut Retry,
    online: bool,
    useful: bool,
    switch: bool,
    error: i32,
    primary: bool,
) -> Action {
    r.failures = r.failures.saturating_add(1);
    if r.failures == 1 {
        r.allowance = if useful { 3 } else { 1 };
    }
    let advance = online && r.kind != PROXY && (switch || r.failures > r.allowance);
    if advance {
        r.failures = 0;
    }
    let (delay_ms, wait) = if r.kind == PROXY {
        (0, 0)
    } else if matches!(error, libc::ECONNRESET | libc::EHOSTUNREACH) {
        let delay = r.delay_ms;
        r.delay_ms = (r.delay_ms * 2).min(400);
        (delay, 1)
    } else if primary {
        (1000, 0)
    } else {
        (0, 0)
    };
    Action {
        next: advance as u32,
        delay_ms,
        wait,
    }
}

// Android can announce the same network repeatedly. Only a real transition
// should wake queued work. Let tgnet decide which requests can be retried.
#[unsafe(no_mangle)]
pub extern "C" fn tgc_network_wake(was_online: bool, online: bool, from: i32, to: i32) -> bool {
    online && (!was_online || from != to)
}

#[cfg(test)]
#[test]
fn network_change_wakes_once() {
    for (before, after, old, new, expected) in [
        (true, false, 1, 0, false),
        (false, false, 0, 0, false),
        (false, true, 0, 0, true),
        (true, true, 0, 0, false),
        (true, true, 0, 1, true),
        (true, true, 1, 0, true),
    ] {
        assert_eq!(tgc_network_wake(before, after, old, new), expected);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_order_and_rotation() {
        assert_eq!(tgc_routes(DOWNLOAD, true, false).flags, [3, 1, 2, 0]);
        assert_eq!(tgc_routes(MEDIA, true, true).flags, [19, 17, 18, 16]);
        assert_eq!(tgc_routes(TEMP, true, true).flags[0], 2048);
        assert_eq!(tgc_routes(UPLOAD, false, true).count, 1);
        assert_eq!(tgc_routes(GENERIC, true, false).count, 2);
        let mut c = Cursor {
            address: 0,
            port: 0,
            wrapped: 0,
        };
        for i in 0..8 {
            assert_eq!((c.address, c.port, c.wrapped), (i / 4, i % 4, 0));
            c = tgc_next_address(c.address, c.port, 2, true);
        }
        assert_eq!((c.address, c.port, c.wrapped), (0, 0, 1));
        assert_eq!(tgc_next_address(0, 0, 2, false).address, 1);
        assert_eq!(tgc_next_address(u32::MAX, u32::MAX, 0, true).wrapped, 1);
    }
    #[test]
    fn deadlines_by_connection_and_transfer_progress() {
        let mut r = tgc_retry_init(GENERIC);
        assert_eq!(tgc_deadline(&r, false, false, false), 12);
        assert_eq!(tgc_deadline(&r, false, true, false), 8);
        for _ in 0..12 {
            assert!(!tgc_lost(&mut r, true, true, true, false, false));
        }
        assert_eq!(tgc_deadline(&r, true, false, false), 16);
        assert!(!tgc_received(&mut r, 512 * 1024 - 1));
        assert!(tgc_received(&mut r, 1));
        assert_eq!(tgc_deadline(&r, true, false, false), 14);
        for _ in 0..8 {
            tgc_received(&mut r, 512 * 1024);
        }
        assert_eq!(tgc_deadline(&r, true, false, false), 4);
        assert_eq!(tgc_deadline(&tgc_retry_init(PUSH), true, false, true), 900);
        assert_eq!(tgc_deadline(&tgc_retry_init(UPLOAD), true, false, true), 40);
        assert_eq!(
            tgc_deadline(&tgc_retry_init(DOWNLOAD), true, false, true),
            25
        );
        assert_eq!(tgc_deadline(&tgc_retry_init(PROXY), false, false, true), 5);
        assert!(!tgc_expired(7000, 3000, 4));
        assert!(tgc_expired(7001, 3000, 4));
        assert!(!tgc_expired(0, 3000, 4));
        assert!(!tgc_expired(i64::MAX, 0, 0));
    }
    #[test]
    fn reconnect_after_reset_and_offline() {
        let mut r = tgc_retry_init(GENERIC);
        for (delay, next) in [(100, 0), (200, 1), (400, 0), (400, 1)] {
            let a = tgc_retry(&mut r, true, false, false, libc::ECONNRESET, true);
            assert_eq!((a.delay_ms, a.next, a.wait), (delay, next, 1));
        }
        tgc_useful(&mut r);
        tgc_received(&mut r, 100);
        for next in [0, 0, 0, 1] {
            assert_eq!(tgc_retry(&mut r, true, true, false, 0, true).next, next);
        }
        assert_eq!(tgc_retry(&mut r, false, false, true, 0, true).next, 0);
        assert_eq!(
            tgc_retry(&mut r, true, false, true, libc::EHOSTUNREACH, true).delay_ms,
            50
        );
        let a = tgc_retry(
            &mut tgc_retry_init(PROXY),
            true,
            false,
            true,
            libc::ECONNRESET,
            true,
        );
        assert_eq!((a.delay_ms, a.next, a.wait), (0, 0, 0));
    }
}
