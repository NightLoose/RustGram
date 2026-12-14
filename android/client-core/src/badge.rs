// SPDX-License-Identifier: GPL-2.0-or-later
//! Optional presentation metadata for a link deliberately inserted by the user.
//! No permissions, account IDs or authentication data are carried in a badge.
//! A tag cannot contain control characters, emoji, links or direction changes.
const HEX: &[u8; 16] = b"0123456789abcdef";
fn valid(t: &str) -> bool {
    t.chars().count() <= 12
        && t.chars()
            .all(|c| matches!(c,'а'..='я'|'А'..='Я'|'ё'|'Ё'|'_'|'0'..='9'|'a'..='z'|'A'..='Z'))
}
fn encode(tag: &str, color: u8, icon: u8) -> Option<String> {
    if color > 5 || icon > 8 || !valid(tag) || (tag.is_empty() && icon == 0 && color != 0) {
        return None;
    }
    let mut out = String::with_capacity(2 + 2 * tag.len());
    out.push(char::from(b'0' + color));
    out.push(char::from(b'0' + icon));
    for v in tag.bytes() {
        out.push(char::from(HEX[usize::from(v >> 4)]));
        out.push(char::from(HEX[usize::from(v & 15)]));
    }
    Some(out)
}
fn nibble(x: u8) -> Option<u8> {
    match x {
        b'0'..=b'9' => Some(x - b'0'),
        b'a'..=b'f' => Some(x - b'a' + 10),
        _ => None,
    }
}
// Return the palette digit, icon digit, then validated plain text.
fn decode(wire: &str) -> Option<String> {
    let s = wire.as_bytes();
    if !(2..=50).contains(&s.len())
        || s.len() % 2 != 0
        || !(b'0'..=b'5').contains(&s[0])
        || !(b'0'..=b'8').contains(&s[1])
    {
        return None;
    }
    let mut out = Vec::with_capacity(26);
    out.extend_from_slice(&s[..2]);
    for pair in s[2..].chunks_exact(2) {
        out.push(nibble(pair[0])? * 16 + nibble(pair[1])?);
    }
    let text = String::from_utf8(out).ok()?;
    if !valid(&text[2..]) || (text.len() == 2 && s[1] == b'0' && s[0] != b'0') {
        return None;
    }
    Some(text)
}
// SAFETY: bridge.cpp supplies separate bounded UTF-16 arrays for one call.
// Use a copied String for validation. No pointers leave this function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_badge(
    src: *const u16,
    n: u32,
    color: i32,
    icon: i32,
    dst: *mut u16,
    capacity: u32,
) -> i32 {
    if src.is_null() || dst.is_null() || n > 50 {
        return -1;
    }
    let units = unsafe { std::slice::from_raw_parts(src, n as usize) };
    let Ok(input) = String::from_utf16(units) else {
        return -1;
    };
    let text = match (color, icon) {
        (-1, -1) => decode(&input),
        (0..=5, 0..=8) => encode(&input, color as u8, icon as u8),
        _ => None,
    };
    let Some(result) = text else {
        return -1;
    };
    let m = result.encode_utf16().count();
    if m > capacity as usize {
        return -1;
    }
    for (i, c) in result.encode_utf16().enumerate() {
        unsafe { dst.add(i).write(c) };
    }
    m as i32
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn badge_palette_and_utf16_roundtrip() {
        for name in [
            "Alice",
            "Ёжик_42",
            "яЯёЁЁж",
            "АБВГДЕЁЖЗИЙК",
            "zephyr_99999",
            "",
        ] {
            for c in 0..6 {
                for i in 0..=8 {
                    if name.is_empty() && i == 0 && c != 0 {
                        continue;
                    }
                    let wire = encode(name, c, i).unwrap();
                    assert!(wire.len() <= 50 && wire.is_ascii());
                    assert_eq!(decode(&wire).unwrap(), format!("{c}{i}{name}"));
                }
            }
        }
        assert_eq!(decode("00").as_deref(), Some("00"));
        assert_eq!(encode("Ёж", 2, 3).as_deref(), Some("23d081d0b6"));
    }
    #[test]
    fn reject_unbounded_or_ambiguous_names() {
        for name in [
            "abcdefghijklM",
            "x\ny",
            "a\0b",
            "u\u{202e}",
            "x\u{200d}",
            "👑",
            "@user",
            "в.в",
            "a b",
            "a/b",
            "x#y",
        ] {
            assert!(encode(name, 1, 1).is_none());
        }
        for wire in [
            "", "0", "00a", "10", "0z", "90", "09", "00ff", "00d0", "0000", "001b", "004A",
            "00e280ae", "zz617a",
        ] {
            assert!(decode(wire).is_none(), "{wire}");
        }
        assert!(encode("Test", 6, 1).is_none());
        assert!(encode("Test", 1, 9).is_none());
        assert!(decode(&format!("00{}", "61".repeat(13))).is_none());
    }
    #[test]
    fn short_output_is_never_partially_written() {
        let src = [0x0061, 0x0062];
        let mut dst = [37u16; 10];
        assert_eq!(
            unsafe { tgc_badge(src.as_ptr(), 2, 0, 2, dst.as_mut_ptr(), 5) },
            -1
        );
        assert_eq!(dst, [37; 10]);
        let bad = [0xd800];
        assert_eq!(
            unsafe { tgc_badge(bad.as_ptr(), 1, 0, 2, dst.as_mut_ptr(), 10) },
            -1
        );
        assert_eq!(dst, [37; 10]);
    }
}

// Parse the complete field. Never turn a pasted phone number, negative dialog ID,
// or two numbers separated by a newline into a different recipient.
fn target(units: &[u16]) -> i64 {
    const LIMIT: i64 = (1 << 52) - 1;
    if units.is_empty() || units.len() > 16 || units[0] == u16::from(b'0') {
        return 0;
    }
    let mut id = 0;
    for &ch in units {
        if !(48..=57).contains(&ch) {
            return 0;
        }
        id = id * 10 + i64::from(ch - 48);
        if id > LIMIT {
            return 0;
        }
    }
    id
}
// The JNI caller passes a borrowed, bounded UTF-16 array.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_tag_target(src: *const u16, n: u32) -> i64 {
    if src.is_null() || n > 16 {
        return 0;
    }
    target(unsafe { std::slice::from_raw_parts(src, n as usize) })
}

#[cfg(test)]
mod targets {
    use super::*;
    fn parse(s: &str) -> i64 {
        target(&s.encode_utf16().collect::<Vec<_>>())
    }
    #[test]
    fn full_id_range() {
        for n in [1, 9, 10, 2_147_483_648, 5_000_000_000, (1_i64 << 52) - 1] {
            assert_eq!(parse(&n.to_string()), n);
        }
        assert_eq!(parse("4503599627370496"), 0);
    }
    #[test]
    fn forbid_silent_retargeting() {
        for s in [
            "",
            "0",
            "07",
            "-10078",
            "+77",
            "1 2",
            "23\n4",
            "5\u{200b}5",
            "44.7",
            "1e3",
            "@NightLoose",
            "４２",
            "٠١",
            "23456789101112131",
            "0x03",
        ] {
            assert_eq!(parse(s), 0, "{s}");
        }
        assert_eq!(target(&[0xd800, 49]), 0);
        assert_eq!(unsafe { tgc_tag_target(std::ptr::null(), 3) }, 0);
    }
    #[test]
    fn decimal_round_trip() {
        let mut seed = 12983_u64;
        for _ in 0..10000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let id = 1 + (seed % ((1u64 << 52) - 1)) as i64;
            assert_eq!(parse(&id.to_string()), id);
        }
    }
}
