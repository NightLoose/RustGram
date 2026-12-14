// SPDX-License-Identifier: GPL-2.0-or-later
//! Filter a locked Android bitmap. Pixel rows may be padded. The C++ owner
//! supplies exclusive access for writes and unlocks on every return path.
use std::slice;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Bitmap {
    base: *mut u8,
    width: u32,
    height: u32,
    stride: u32,
}

impl Bitmap {
    fn layout(self, bpp: usize) -> Option<(usize, usize, usize, usize)> {
        let (w, h, stride) = (
            self.width as usize,
            self.height as usize,
            self.stride as usize,
        );
        let row = w.checked_mul(bpp)?;
        let bytes = stride.checked_mul(h.checked_sub(1)?)?.checked_add(row)?;
        if w == 0 || row > stride || bytes > isize::MAX as usize || self.base.is_null() {
            return None;
        }
        Some((w, h, stride, bytes))
    }
}

type Pixel = [u8; 4];

#[inline(always)]
fn unpack(p: Pixel) -> u64 {
    let v = u32::from_le_bytes(p) as u64;
    let pairs = (v | (v << 16)) & 0x0000_ffff_0000_ffff;
    (pairs | (pairs << 8)) & 0x00ff_00ff_00ff_00ff
}
#[inline(always)]
fn pack(v: u64) -> Pixel {
    let p = (v | (v >> 8)) & 0x0000_ffff_0000_ffff;
    ((p | (p >> 16)) as u32).to_le_bytes()
}

// A triangle kernel is two box filters. Its second difference needs only
// three adjacent-window samples. Extend both edges by their nearest pixel.
#[inline]
fn filter(src: &[Pixel], dst: &mut [u8], stride: usize, r: usize) {
    let last = src.len() - 1;
    let div = ((r + 1) * (r + 1)) as i32;
    if r <= 15 && (div as u32).is_power_of_two() {
        // Four unsigned 16-bit lanes. 255 * (15+1)^2 fits without carry.
        let shift = div.trailing_zeros();
        let first = unpack(src[0]);
        let mut sum = first * ((r + 1) * (r + 2) / 2) as u64;
        let mut delta = 0u64.wrapping_sub(first * r as u64);
        for i in 1..=r {
            let v = unpack(src[i.min(last)]);
            sum += v * (r + 1 - i) as u64;
            delta = delta.wrapping_add(v);
        }
        for (x, out) in dst.chunks_mut(stride).take(src.len()).enumerate() {
            out[..4].copy_from_slice(&pack((sum >> shift) & 0x00ff_00ff_00ff_00ff));
            delta = delta
                .wrapping_add(unpack(src[x.saturating_sub(r + 1)]))
                .wrapping_add(unpack(src[(x + r + 1).min(last)]))
                .wrapping_sub(unpack(src[x]) * 2);
            sum = sum.wrapping_add(delta);
        }
    } else {
        let mut sum = [0i32; 4];
        let mut delta = [0i32; 4];
        for c in 0..4 {
            sum[c] = i32::from(src[0][c]) * (((r + 1) * (r + 2) / 2) as i32);
            delta[c] = -(r as i32) * i32::from(src[0][c]);
        }
        for i in 1..=r {
            let px = src[i.min(last)];
            for c in 0..4 {
                sum[c] += i32::from(px[c]) * (r + 1 - i) as i32;
                delta[c] += i32::from(px[c]);
            }
        }
        // Exact on [0,255*d] since 255*d*d < 2^32 for d <= 4096.
        let mul = (1u64 << 32).div_ceil(div as u64);
        for (x, out) in dst.chunks_mut(stride).take(src.len()).enumerate() {
            let (a, b, c) = (
                src[x.saturating_sub(r + 1)],
                src[x],
                src[(x + r + 1).min(last)],
            );
            for k in 0..4 {
                out[k] = if div <= 4096 {
                    ((sum[k] as u64 * mul) >> 32) as u8
                } else {
                    (sum[k] / div) as u8
                };
                delta[k] += i32::from(a[k]) + i32::from(c[k]) - 2 * i32::from(b[k]);
                sum[k] += delta[k];
            }
        }
    }
}

fn rgba_blur(data: &mut [u8], w: usize, h: usize, stride: usize, r: usize) -> bool {
    let mut scratch = Vec::<Pixel>::new();
    if scratch.try_reserve_exact(w.max(h)).is_err() {
        return false;
    }
    scratch.resize(w.max(h), [0; 4]);
    for row in data.chunks_mut(stride) {
        let line = &mut scratch[..w];
        line.as_flattened_mut().copy_from_slice(&row[..4 * w]);
        filter(line, &mut row[..4 * w], 4, r);
    }
    for x in 0..w {
        let col = &mut data[x * 4..];
        let line = &mut scratch[..h];
        for (p, s) in line.iter_mut().zip(col.chunks(stride)) {
            p.copy_from_slice(&s[..4]);
        }
        filter(line, col, stride, r);
    }
    true
}

// Expand each input pixel once, then stream the three windows without
// per-pixel bounds clamping. The border repeats the closest actual sample.
#[inline]
fn packed_pass(s: &mut [u64], n: usize, r: usize, shift: u32, mut store: impl FnMut(usize, u64)) {
    let a = r + 1;
    let first = s[a];
    let last = s[a + n - 1];
    s[..a].fill(first);
    s[a + n..a + n + a].fill(last);
    let mut sum = first * ((r + 1) * (r + 2) / 2) as u64;
    let mut delta = 0u64.wrapping_sub(first * r as u64);
    for i in 1..=r {
        sum += s[a + i] * (a - i) as u64;
        delta = delta.wrapping_add(s[a + i]);
    }
    let row = &s[..n + 2 * a];
    for (i, ((&l, &m), &h)) in row.iter().zip(&row[a..]).zip(&row[2 * a..]).enumerate() {
        store(i, (sum >> shift) & 0x00ff00ff00ff00ff);
        delta = delta.wrapping_add(l).wrapping_add(h).wrapping_sub(m * 2);
        sum = sum.wrapping_add(delta);
    }
}

// Work on contiguous byte lanes so the compiler can vectorise the image
// interior in both directions. Each pass rounds independently, like Telegram.
#[inline(always)]
fn convolve<const R: usize, const SHIFT: u32>(src: &[u8], dst: &mut [u8], step: usize) {
    let n = dst.len();
    let len = n + 2 * R * step;
    let input = &src[..len];
    for (i, p) in dst.iter_mut().enumerate() {
        let mut sum = (R as u16 + 1) * input[i + R * step] as u16;
        for k in 0..R {
            let l = input[i + k * step] as u16;
            let r = input[i + (2 * R - k) * step] as u16;
            sum += (k as u16 + 1) * (l + r);
        }
        *p = (sum >> SHIFT) as u8;
    }
}

fn thumb_rgba<const R: usize, const SHIFT: u32>(
    data: &mut [u8],
    w: usize,
    h: usize,
    stride: usize,
) {
    let n = 4 * w;
    let mut line = vec![0u8; n + R * 8];
    let mut work = vec![0u8; n * (h + 2 * R)];
    for (y, src) in data.chunks(stride).enumerate() {
        line[4 * R..4 * R + n].copy_from_slice(&src[..n]);
        for i in 0..R {
            line[4 * i..4 * i + 4].copy_from_slice(&src[..4]);
            let idx = (R + i) * 4 + n;
            line[idx..idx + 4].copy_from_slice(&src[n - 4..n]);
        }
        let start = (y + R) * n;
        convolve::<R, SHIFT>(&line, &mut work[start..start + n], 4);
    }
    for k in 0..R {
        work.copy_within(R * n..(R + 1) * n, k * n);
        work.copy_within((R + h - 1) * n..(R + h) * n, (R + h + k) * n);
    }
    for (y, dst) in data.chunks_mut(stride).enumerate() {
        convolve::<R, SHIFT>(&work[y * n..], &mut dst[..n], n);
    }
}

fn thumbnail<const RGB565: bool>(
    data: &mut [u8],
    w: usize,
    h: usize,
    stride: usize,
    r: usize,
) -> bool {
    if !RGB565 {
        match r {
            1 => {
                return {
                    thumb_rgba::<1, 2>(data, w, h, stride);
                    true
                };
            }
            3 => {
                return {
                    thumb_rgba::<3, 4>(data, w, h, stride);
                    true
                };
            }
            7 => {
                return {
                    thumb_rgba::<7, 6>(data, w, h, stride);
                    true
                };
            }
            _ => {}
        }
    }
    let shift = match r {
        1 => 2,
        3 => 4,
        _ => 6,
    };
    let start = r + 1;
    let mut tmp = vec![0u64; w.max(h) + 2 * start];
    let mut mid = if RGB565 {
        vec![0u32; w * h]
    } else {
        Vec::new()
    };
    for (y, row) in data.chunks_mut(stride).enumerate() {
        let work = &mut tmp[start..start + w];
        if RGB565 {
            for (v, p) in work.iter_mut().zip(row.chunks_exact(2)) {
                let x = u64::from(u16::from_le_bytes([p[0], p[1]]));
                *v = ((x >> 11) * 255 / 31)
                    | ((((x >> 5) & 63) * 255 / 63) << 16)
                    | (((x & 31) * 255 / 31) << 32);
            }
            let dst = &mut mid[y * w..(y + 1) * w];
            packed_pass(&mut tmp, w, r, shift, |i, v| {
                dst[i] = u32::from_le_bytes(pack(v))
            });
        } else {
            for (v, p) in work.iter_mut().zip(row.chunks_exact(4)) {
                *v = unpack([p[0], p[1], p[2], p[3]]);
            }
            packed_pass(&mut tmp, w, r, shift, |i, v| {
                row[i * 4..i * 4 + 4].copy_from_slice(&pack(v))
            });
        }
    }
    for x in 0..w {
        let work = &mut tmp[start..start + h];
        if RGB565 {
            for (v, p) in work.iter_mut().zip(mid[x..].iter().step_by(w)) {
                *v = unpack(p.to_le_bytes());
            }
            packed_pass(&mut tmp, h, r, shift, |y, v| {
                let i = y * stride + x * 2;
                let px = (((v & 0xf8) << 8) | ((v >> 13) & 0x7e0) | ((v >> 35) & 31)) as u16;
                data[i..i + 2].copy_from_slice(&px.to_le_bytes());
            });
        } else {
            for (v, p) in work.iter_mut().zip(data[x * 4..].chunks(stride)) {
                *v = unpack([p[0], p[1], p[2], p[3]]);
            }
            packed_pass(&mut tmp, h, r, shift, |y, v| {
                let i = y * stride + x * 4;
                data[i..i + 4].copy_from_slice(&pack(v));
            });
        }
    }
    true
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_blur(img: Bitmap, radius: i32, small: bool, rgb565: bool) -> bool {
    let Some((w, h, stride, size)) = img.layout(if rgb565 { 2 } else { 4 }) else {
        return false;
    };
    if !(1..=2047).contains(&radius) || (rgb565 && !small) {
        return false;
    }
    let r = radius as usize;
    if small && (r == 2 || r > 15 || w * h > 150 * 150 || w.min(h) <= 2 * r + 1) {
        return false;
    }
    // SAFETY: Android owns the locked pixels. All offsets and strides were
    // checked against the layout, including the partial last row.
    let data = unsafe { slice::from_raw_parts_mut(img.base, size) };
    if small {
        if rgb565 {
            thumbnail::<true>(data, w, h, stride, r)
        } else {
            thumbnail::<false>(data, w, h, stride, r)
        }
    } else {
        rgba_blur(data, w, h, stride, r)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_invert_needed(img: Bitmap) -> bool {
    let Some((w, h, stride, size)) = img.layout(4) else {
        return false;
    };
    if w * h > 150 * 150 {
        return false;
    }
    let mut alpha = false;
    let (mut total, mut dark) = (0u32, 0u32);
    let data = unsafe { slice::from_raw_parts(img.base, size) };
    for row in data.chunks(stride) {
        for p in row[..4 * w].chunks_exact(4) {
            alpha |= p[3] != 255;
            if p[3] == 0 {
                continue;
            }
            total += 1;
            let a = f32::from(p[3]) / 255.;
            let mx = (f32::from(p[0].max(p[1]).max(p[2])) * a) as u32;
            let mn = (f32::from(p[0].min(p[1]).min(p[2])) * a) as u32;
            if mx < 64 && (mx == 0 || 10 * (mx - mn) < mx) {
                dark += 1;
            }
        }
    }
    alpha && total != 0 && f64::from(dark as f32 / total as f32) > 0.85
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_average(
    img: Bitmap,
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
) -> u32 {
    let Some((_, _, stride, size)) = img.layout(4) else {
        return 0;
    };
    if right <= left || bottom <= top || right > img.width || bottom > img.height {
        return 0;
    }
    let bytes = unsafe { slice::from_raw_parts(img.base, size) };
    let mut sums = [0u64; 4];
    for y in top..bottom {
        let base = y as usize * stride;
        let row = &bytes[base + 4 * left as usize..base + 4 * right as usize];
        for p in row.chunks_exact(4) {
            for i in 0..4 {
                sums[i] += u64::from(p[i]);
            }
        }
    }
    let n = u64::from(right - left) * u64::from(bottom - top);
    let [r, g, b, a] = sums.map(|v| (v / n) as u8);
    u32::from_be_bytes([a, r, g, b])
}

// Photo enhancer. One histogram is sufficient because the cumulative
// distribution can be written directly into the GL texture after clipping.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_enhance(src: *const u8, w: u32, h: u32, dst: *mut u8) -> bool {
    let (w, h) = (w as usize, h as usize);
    let Some(bytes) = w.checked_mul(h).and_then(|n| n.checked_mul(4)) else {
        return false;
    };
    if src.is_null() || dst.is_null() || bytes > i32::MAX as usize || w == 0 || h == 0 {
        return false;
    }
    // The adapter has verified the full input and output direct capacities.
    let mut hist = [[0u32; 256]; 16];
    let xmul = 4. / w as f32;
    let ymul = 4. / h as f32;
    let mut cuts = [0usize; 5];
    cuts[4] = w;
    // Preserve Telegram's float rounding at the three tile boundaries.
    for (i, cut) in cuts.iter_mut().enumerate().take(4).skip(1) {
        *cut = (w * i).div_ceil(4);
        while *cut > 0 && (*cut - 1) as f32 * xmul >= i as f32 {
            *cut -= 1;
        }
        while *cut < w && (*cut as f32) * xmul < i as f32 {
            *cut += 1;
        }
    }
    let data = unsafe { slice::from_raw_parts(src, bytes) };
    for (y, row) in data.chunks_exact(w * 4).enumerate() {
        let ty = ((y as f32 * ymul) as usize).min(3);
        for x in 0..4 {
            let bins = &mut hist[ty * 4 + x];
            for pixel in row[4 * cuts[x]..4 * cuts[x + 1]].chunks_exact(4) {
                bins[pixel[2] as usize] += 1;
            }
        }
    }
    let area = ((w / 4) * (h / 4)).max(1) as f32;
    let cap = ((1.25 * area / 256.) as u32).max(1);
    let scale = 255. / area;
    let out = unsafe { slice::from_raw_parts_mut(dst, 16 * 256 * 4) };
    for (bins, tile) in hist.iter_mut().zip(out.chunks_exact_mut(1024)) {
        let mut extra = 0;
        for n in bins.iter_mut() {
            extra += n.saturating_sub(cap);
            *n = (*n).min(cap);
        }
        let mut value = 0;
        let mut low = None;
        for (j, n) in bins.iter_mut().enumerate() {
            value += *n + extra / 256 + u32::from((j as u32) < extra % 256);
            *n = (value as f32 * scale).min(255.) as u32;
            if value != 0 {
                low.get_or_insert(*n as u8);
            }
        }
        for (&n, p) in bins.iter().zip(tile.chunks_exact_mut(4)) {
            p.copy_from_slice(&[n as u8, low.unwrap_or(0), bins[255] as u8, 255]);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_layout_before_writing() {
        let mut bytes = [91u8; 32];
        let normal = Bitmap {
            base: bytes.as_mut_ptr(),
            width: 4,
            height: 2,
            stride: 16,
        };
        for bad in [
            Bitmap { width: 0, ..normal },
            Bitmap {
                height: 0,
                ..normal
            },
            Bitmap {
                stride: 15,
                ..normal
            },
            Bitmap {
                base: std::ptr::null_mut(),
                ..normal
            },
        ] {
            assert!(!unsafe { tgc_blur(bad, 3, false, false) });
        }
        for r in [-1, 0, 2048] {
            assert!(!unsafe { tgc_blur(normal, r, false, false) });
        }
        assert_eq!(bytes, [91u8; 32]);
    }

    #[test]
    fn uniform_blur_preserves_padding_and_alpha() {
        let mut src = vec![171u8; 100 * 21];
        for row in src.chunks_mut(100) {
            for pixel in row[..92].chunks_exact_mut(4) {
                pixel.copy_from_slice(&[0, 129, 255, 37]);
            }
        }
        for r in [1, 3, 7, 12, 64, 2047] {
            for small in [false, true] {
                if small && r > 7 {
                    continue;
                }
                let mut tmp = src.clone();
                let img = Bitmap {
                    base: tmp.as_mut_ptr(),
                    width: 23,
                    height: 21,
                    stride: 100,
                };
                assert!(unsafe { tgc_blur(img, r, small, false) });
                assert_eq!(tmp, src);
            }
        }
    }

    #[test]
    fn top_edge_repeats_each_columns_own_pixel() {
        let mut src = [0u8; 24];
        src[8] = 240;
        let img = Bitmap {
            base: src.as_mut_ptr(),
            width: 3,
            height: 2,
            stride: 12,
        };
        assert!(unsafe { tgc_blur(img, 1, false, false) });
        assert_eq!([src[0], src[4], src[8]], [0, 45, 135]);
        assert_eq!([src[12], src[16], src[20]], [0, 15, 45]);
    }

    #[test]
    fn transparent_pixels_and_subrectangles() {
        let mut src = [0u8; 20];
        let img = Bitmap {
            base: src.as_mut_ptr(),
            width: 2,
            height: 2,
            stride: 12,
        };
        assert!(!unsafe { tgc_invert_needed(img) });
        src[12..16].copy_from_slice(&[1, 1, 1, 127]);
        assert!(unsafe { tgc_invert_needed(img) });
        assert_eq!(unsafe { tgc_average(img, 0, 1, 1, 2) }, 0x7f010101);
        assert_eq!(unsafe { tgc_average(img, 1, 2, 2, 2) }, 0);
        assert_eq!(unsafe { tgc_average(img, 0, 0, 3, 2) }, 0);
    }

    #[test]
    fn contrast_writes_only_the_declared_texture() {
        let src = [0u8; 4 * 4 * 4];
        let mut dst = [19; 16386];
        assert!(!unsafe { tgc_enhance(src.as_ptr(), 0, 4, dst[1..].as_mut_ptr()) });
        assert!(dst.iter().all(|&b| b == 19));
        assert!(unsafe { tgc_enhance(src.as_ptr(), 4, 4, dst[1..].as_mut_ptr()) });
        assert!(dst[1..16385].iter().all(|&b| b == 255));
        assert_eq!([dst[0], dst[16385]], [19, 19]);
    }
}
