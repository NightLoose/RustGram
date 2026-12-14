// SPDX-License-Identifier: GPL-2.0-or-later
//! Telegram's case-preserving search fold, translated from LocaleController.
//! UTF-16 units outside the replacement table pass through, including emoji.
//! Uppercase handling is deliberately left to the platform's locale rules.
use std::slice;

mod table {
    include!("search_table.inc.rs");
}

fn fold(src: &[u16], ru: bool, dst: &mut [u16]) -> usize {
    let mut n = 0;
    for &ch in src {
        let replacement = if ch < 128 {
            None
        } else {
            table::lookup(ch, ru)
        };
        if let Some(bytes) = replacement {
            for &c in bytes {
                dst[n] = u16::from(c);
                n += 1;
            }
        } else {
            dst[n] = ch;
            n += 1;
        }
    }
    n
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_search_fold(
    input: *const u16,
    len: u32,
    ru: bool,
    output: *mut u16,
) -> i32 {
    if len == 0 {
        return 0;
    }
    if input.is_null()
        || output.is_null()
        || len as usize > isize::MAX as usize / 6
        || len > i32::MAX as u32 / 3
    {
        return -1;
    }
    // SAFETY: adapter owns a separate buffer of three UTF-16 units per source unit.
    let input = unsafe { slice::from_raw_parts(input, len as usize) };
    let output = unsafe { slice::from_raw_parts_mut(output, len as usize * 3) };
    fold(input, ru, output) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(s: &str, ru: bool) -> String {
        let src: Vec<_> = s.encode_utf16().collect();
        let mut dst = vec![0; 3 * src.len()];
        let len = fold(&src, ru, &mut dst);
        String::from_utf16(&dst[..len]).unwrap()
    }
    #[test]
    fn transliteration_preserves_symbols_and_case() {
        assert_eq!(
            run("ёлка, щука и подъезд 🙂", true),
            "yolka, schuka i podezd 🙂"
        );
        assert_eq!(run("ёлка café", false), "ёлка cafe");
        assert_eq!(run("Ёж 42", true), "Ёzh 42");
        assert_eq!(run("ьъ", true), "");
    }
    #[test]
    fn every_code_unit_respects_the_bound() {
        let src: Vec<_> = (0..=u16::MAX).collect();
        let mut dst = vec![0; src.len() * 3];
        for ru in [true, false] {
            let n = fold(&src, ru, &mut dst);
            assert!(n <= 3 * src.len());
        }
    }
}
