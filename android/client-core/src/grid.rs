// SPDX-License-Identifier: GPL-2.0-or-later
//! ExtendedGridLayoutManager. Each nonempty row ends in a negative span.
//! Positive ratios are width/height, 0 requests an entire row and a
//! negative ratio fills the remaining space (Size.full).
fn finish(row: &mut [i32], left: i32, stretch: bool) {
    if row.is_empty() {
        return;
    }
    if stretch && left > 0 {
        let each = left / row.len() as i32;
        let remainder = left % row.len() as i32;
        for span in row.iter_mut() {
            *span += each
        }
        row[row.len() - 1] += remainder;
    }
    let i = row.len() - 1;
    row[i] = -row[i];
}

fn layout(ratios: &[f32], columns: i32, width: i32, height: i32, stretch: bool, out: &mut [i32]) {
    let width = if width <= 0 { 100.0 } else { width as f32 };
    let mut first = 0;
    let mut left = columns;
    for (i, &aspect) in ratios.iter().enumerate() {
        let needed = if aspect < 0.0 {
            left
        } else if aspect == 0.0 || !aspect.is_finite() {
            columns
        } else {
            ((columns as f32 * (aspect * height as f32 / width)) as i32).clamp(1, columns)
        };
        if needed > left {
            finish(&mut out[first..i], left, true);
            first = i;
            left = columns;
        }
        out[i] = needed;
        left -= needed;
        if left == 0 {
            finish(&mut out[first..=i], 0, false);
            first = i + 1;
            left = columns;
        }
    }
    finish(&mut out[first..], left, stretch)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_grid(
    ratios: *const f32,
    items: i32,
    columns: i32,
    width: i32,
    height: i32,
    stretch: bool,
    out: *mut i32,
) -> bool {
    if items < 0
        || columns < 1
        || items as usize > isize::MAX as usize / 4
        || ratios.is_null()
        || out.is_null()
    {
        return false;
    }
    // SAFETY: bridge passes two distinct arrays of equal length.
    let input = unsafe { std::slice::from_raw_parts(ratios, items as usize) };
    let output = unsafe { std::slice::from_raw_parts_mut(out, items as usize) };
    layout(input, columns, width, height, stretch, output);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_rows_headers_and_tail() {
        let mut spans = [0; 7];
        layout(
            &[0., 1., 1., 1., 1., 1., 1.],
            100,
            400,
            100,
            true,
            &mut spans,
        );
        assert_eq!(spans, [-100, 25, 25, 25, -25, 50, -50]);
        layout(
            &[1., -1., 1., 0., 1., 1., 1.],
            100,
            400,
            100,
            false,
            &mut spans,
        );
        assert_eq!(spans, [25, -75, -100, -100, 25, 25, -25]);
    }
    #[test]
    fn tiny_thumbnails_never_get_zero_width() {
        let mut spans = [0; 5];
        layout(&[0.2; 5], 3, 1080, 100, true, &mut spans);
        assert_eq!(spans, [1, 1, -1, 1, -2]);
    }
    #[test]
    fn many_media_items_preserve_width() {
        let data: Vec<_> = (0..10000).map(|i| (i % 37) as f32 / 10.0).collect();
        let mut spans = vec![0; data.len()];
        for cols in [1, 3, 7, 100, 120] {
            layout(&data, cols, 1080, 300, true, &mut spans);
            let mut used = 0;
            for &n in &spans {
                assert!(n != 0);
                used += n.abs();
                if n < 0 {
                    assert_eq!(used, cols);
                    used = 0
                }
            }
            assert_eq!(used, 0);
        }
    }
}
