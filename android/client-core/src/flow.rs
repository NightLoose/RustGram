// SPDX-License-Identifier: GPL-2.0-or-later
//! Only elapsed time, never user input or credentials.
#[unsafe(no_mangle)]
pub extern "C" fn tgc_countdown(remaining: i32, previous: i64, now: i64) -> u64 {
    let left = i64::from(remaining)
        .saturating_sub(now.saturating_sub(previous).max(0))
        .max(0) as u64;
    if left == 0 {
        0
    } else {
        left | ((((left - 1) % 1000) + 1) << 32)
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_time_parts(seconds: i32) -> u64 {
    let s = seconds.max(0) as u64;
    (s % 60) | ((s / 60 % 60) << 8) | ((s / 3600 % 24) << 16) | ((s / 86400) << 24)
}
fn coord(t: f64, a: f64, b: f64) -> f64 {
    let u = 1. - t;
    3. * t * u * (a * u + b * t) + t * t * t
}
fn sample(x: f64, [a, b, c, d]: [f64; 4]) -> f32 {
    if x == 0. || x == 1. {
        return x as f32;
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..28 {
        let t = (lo + hi) * 0.5;
        if coord(t, a, c) < x { lo = t } else { hi = t }
    }
    coord((lo + hi) * 0.5, b, d) as f32
}
// The adapter owns len writable floats. No JVM callbacks while populating a table.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_curve(
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    out: *mut f32,
    len: u32,
) -> bool {
    if out.is_null()
        || !(2..=4097).contains(&len)
        || !(0.0..=1.0).contains(&a)
        || !(0.0..=1.0).contains(&c)
        || !b.is_finite()
        || !d.is_finite()
    {
        return false;
    }
    let pts = [a, b, c, d].map(f64::from);
    let values = unsafe { std::slice::from_raw_parts_mut(out, len as usize) };
    for (i, p) in values.iter_mut().enumerate() {
        *p = sample(i as f64 / f64::from(len - 1), pts)
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn countdown_limits() {
        for n in [0, 1, 999, 1000, 1500, 60000, i32::MAX] {
            for dt in [-5, 0, 1, 999, 1000, 75001, i64::MAX - 1000] {
                let v = tgc_countdown(n, 1000, 1000 + dt);
                let left = v as u32;
                assert_eq!(i64::from(left), (i64::from(n) - dt.max(0)).max(0));
                if left == 0 {
                    assert_eq!(v, 0)
                } else {
                    assert!((1..=1000).contains(&(v >> 32)));
                    assert_eq!((u64::from(left) - (v >> 32)) % 1000, 0)
                }
            }
        }
    }
    #[test]
    fn round_trip_hours() {
        for s in [-1, 0, 59, 60, 3600, 86400, 90061, i32::MAX] {
            let v = tgc_time_parts(s);
            assert_eq!(
                (v & 255) + ((v >> 8) & 255) * 60 + ((v >> 16) & 255) * 3600 + (v >> 24) * 86400,
                s.max(0) as u64
            )
        }
    }
    #[test]
    fn curves_within_tolerance() {
        let mut buf = [0f32; 1025];
        let mut max_error = 0f64;
        for [a, b, c, d] in [
            [0.25, 0.1, 0.25, 1.],
            [0., 0., 0.58, 1.],
            [0.23, 1., 0.32, 1.],
            [0.42, 0., 1., 1.],
            [0.42, 0., 0.58, 1.],
            [0.34, 1.56, 0.64, 1.],
        ] {
            assert!(unsafe { tgc_curve(a, b, c, d, buf.as_mut_ptr(), 1025) });
            for i in 0..=10000 {
                let x = i as f64 / 10000.;
                let pos = x * 1024.;
                let j = (pos as usize).min(1023);
                let v = f64::from(buf[j]) + (pos - j as f64) * f64::from(buf[j + 1] - buf[j]);
                max_error =
                    max_error.max((v - f64::from(sample(x, [a, b, c, d].map(f64::from)))).abs());
            }
        }
        println!("60006 checks, max error {max_error}");
        assert!(max_error < 0.00002);
        assert!(buf[800] > 1.);
    }
    #[test]
    fn invalid_curve() {
        let mut b = [0f32; 5];
        assert!(!unsafe { tgc_curve(f32::NAN, 0., 1., 1., b.as_mut_ptr(), 5) });
    }
}
