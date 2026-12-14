// SPDX-License-Identifier: GPL-2.0-or-later
//! NativeByteBuffer primitive and TL field codec. Each operation checks the
//! entire extent before writing, reading, or advancing. DirectByteBuffer
//! memory is owned by C++/JNI. Never form a slice over uninitialized capacity.
use std::ptr;

const FALSE: u32 = 0xbc79_9737;
const TRUE: u32 = 0x9972_75b5;
const MAX_TL: u32 = 0xff_ffff;
const BYTE: u8 = 1;
const BOOL: u8 = 2;
const INT: u8 = 4;
const BIG_INT: u8 = 5;
const LONG: u8 = 8;

#[repr(C)]
pub struct Cursor {
    data: *mut u8,
    position: u32,
    limit: u32,
    capacity: u32,
    counting: bool,
}

fn layout(len: u32, tl: bool) -> Option<(u32, u32)> {
    if !tl {
        return Some((0, len));
    }
    if len > MAX_TL {
        return None;
    }
    let prefix = if len < 254 { 1 } else { 4 };
    Some((prefix, (prefix + len + 3) & !3))
}

impl Cursor {
    fn fits(&self, n: u32) -> bool {
        !self.counting
            && !self.data.is_null()
            && self.limit <= self.capacity
            && self.position <= self.limit
            && n <= self.limit - self.position
            && self.limit as usize <= isize::MAX as usize
    }
    fn count(&mut self, n: u32) -> bool {
        let Some(next) = self.capacity.checked_add(n) else {
            return false;
        };
        self.capacity = next;
        true
    }

    // SAFETY: self.data covers capacity and the source contains offset+len
    // readable bytes unless counting. memmove permits overlap, e.g. a slice
    // of the very same buffer. Write the prefix last in that case.
    unsafe fn write(&mut self, src: *const u8, offset: u32, len: u32, tl: bool) -> bool {
        let Some((prefix, total)) = layout(len, tl) else {
            return false;
        };
        if self.counting {
            return self.count(total);
        }
        if !self.fits(total)
            || (len != 0 && src.is_null())
            || offset
                .checked_add(len)
                .is_none_or(|n| n as usize > isize::MAX as usize)
        {
            return false;
        }
        unsafe {
            let base = self.data.add(self.position as usize);
            if len != 0 {
                ptr::copy(
                    src.add(offset as usize),
                    base.add(prefix as usize),
                    len as usize,
                );
            }
            if tl {
                if prefix == 1 {
                    base.write(len as u8)
                } else {
                    base.cast::<u32>()
                        .write_unaligned(((len << 8) | 254).to_le())
                }
                let used = prefix + len;
                ptr::write_bytes(base.add(used as usize), 0, (total - used) as usize);
            }
        }
        self.position += total;
        true
    }

    // SAFETY: the initialized interval [position,limit) is readable. Validate
    // the header before fetching the variable-length content.
    unsafe fn take(&mut self, raw: u32, tl: bool) -> Option<(*mut u8, u32)> {
        if !self.fits(u32::from(tl)) {
            return None;
        }
        let base = unsafe { self.data.add(self.position as usize) };
        let len = if tl {
            match unsafe { base.read() } {
                255 => return None,
                254 => {
                    if !self.fits(4) {
                        return None;
                    }
                    let n = u32::from_le(unsafe { base.cast::<u32>().read_unaligned() }) >> 8;
                    if n < 254 {
                        return None;
                    }
                    n
                }
                n => u32::from(n),
            }
        } else {
            raw
        };
        let (prefix, total) = layout(len, tl)?;
        if !self.fits(total) {
            return None;
        }
        self.position += total;
        Some((base.wrapping_add(prefix as usize), len))
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_put(
    c: &mut Cursor,
    src: *const u8,
    offset: u32,
    len: u32,
    tl: bool,
) -> bool {
    unsafe { c.write(src, offset, len, tl) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_take(c: &mut Cursor, len: &mut u32, tl: bool) -> *mut u8 {
    if let Some((data, size)) = unsafe { c.take(*len, tl) } {
        *len = size;
        data
    } else {
        ptr::null_mut()
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_skip(c: &mut Cursor, n: u32) {
    if c.counting {
        c.count(n);
    } else if c.fits(n) {
        c.position += n
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_compact(c: &mut Cursor) {
    if !c.fits(0) {
        return;
    }
    let left = c.limit - c.position;
    if left != 0 {
        // SAFETY: checked remaining bytes, ranges may overlap.
        unsafe { ptr::copy(c.data.add(c.position as usize), c.data, left as usize) }
    }
    c.position = left;
    c.limit = c.capacity;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_put_number(c: &mut Cursor, kind: u8, value: u64) -> bool {
    let (n, value) = match kind {
        BYTE => (1, value),
        BOOL => (4, u64::from(if value == 0 { FALSE } else { TRUE })),
        INT => (4, value),
        LONG => (8, value),
        _ => return false,
    };
    let bytes = value.to_le_bytes();
    unsafe { c.write(bytes.as_ptr(), 0, n, false) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_get_number(c: &mut Cursor, kind: u8, out: &mut u64) -> bool {
    let n = match kind {
        BYTE => 1,
        INT | BIG_INT | BOOL => 4,
        LONG => 8,
        _ => return false,
    };
    let Some((p, _)) = (unsafe { c.take(n, false) }) else {
        return false;
    };
    let mut bytes = [0u8; 8];
    // SAFETY: take checked the entire primitive, local array is disjoint.
    unsafe { ptr::copy_nonoverlapping(p, bytes.as_mut_ptr(), n as usize) };
    let bits = u64::from_le_bytes(bytes);
    *out = match kind {
        BIG_INT => u64::from((bits as u32).swap_bytes()),
        BOOL => match bits as u32 {
            TRUE => 1,
            FALSE => 0,
            _ => {
                c.position -= n;
                return false;
            }
        },
        _ => bits,
    };
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cursor(v: &mut [u8]) -> Cursor {
        Cursor {
            data: v.as_mut_ptr(),
            position: 0,
            limit: v.len() as u32,
            capacity: v.len() as u32,
            counting: false,
        }
    }
    #[test]
    fn little_endian_tl_golden() {
        let mut v = [0; 20];
        let mut c = cursor(&mut v);
        unsafe {
            assert!(tgc_put_number(&mut c, INT, 0xdeadbeef));
            assert!(tgc_put_number(&mut c, LONG, 0x8877665544332211));
            assert!(tgc_put_number(&mut c, BOOL, 1));
            assert!(tgc_put_number(&mut c, BOOL, 0));
        }
        assert_eq!(
            v,
            [
                0xef, 0xbe, 0xad, 0xde, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0xb5, 0x75,
                0x72, 0x99, 0x37, 0x97, 0x79, 0xbc
            ]
        );
        c.position = 0;
        for (kind, expected) in [
            (BIG_INT, 0xefbeadde),
            (LONG, 0x8877665544332211),
            (BOOL, 1),
            (BOOL, 0),
        ] {
            let mut out = 0;
            assert!(unsafe { tgc_get_number(&mut c, kind, &mut out) });
            assert_eq!(out, expected);
        }
    }
    #[test]
    fn lengths_padding_and_truncation() {
        for n in (0..=260).chain([511, 512, 1024, 65536]) {
            let src = vec![42u8; n];
            let mut buf = vec![0xff; n + 10];
            let mut c = cursor(&mut buf);
            c.position = 1;
            assert!(unsafe { c.write(src.as_ptr(), 0, n as u32, true) });
            let header = if n < 254 { 1 } else { 4 };
            let size = (n + header).next_multiple_of(4);
            assert_eq!(c.position as usize, size + 1);
            if header == 1 {
                assert_eq!(buf[1], n as u8)
            } else {
                assert_eq!(&buf[1..5], &[254, n as u8, (n >> 8) as u8, (n >> 16) as u8])
            }
            assert!(buf[1 + header + n..1 + size].iter().all(|v| *v == 0));
            assert_eq!(buf[size + 1], 0xff);
            c.limit = c.position - 1;
            c.position = 1;
            assert!(unsafe { c.take(0, true) }.is_none());
            assert_eq!(c.position, 1);
            c.limit += 1;
            let (p, l) = unsafe { c.take(0, true) }.unwrap();
            assert_eq!(l as usize, n);
            assert_eq!(unsafe { std::slice::from_raw_parts(p, n) }, src);
        }
    }
    #[test]
    fn rejects_noncanonical_headers_and_unknown_bool() {
        for mut buf in [
            [255, 0, 0, 0],
            [254, 0, 0, 0],
            [254, 253, 0, 0],
            [254, 255, 255, 255],
        ] {
            let mut c = cursor(&mut buf);
            assert!(unsafe { c.take(0, true) }.is_none());
            assert!(!unsafe { tgc_get_number(&mut c, BOOL, &mut 0) });
            assert_eq!(c.position, 0);
        }
    }
    #[test]
    fn failed_write_does_not_change_storage() {
        let mut v = [0x55; 7];
        let mut c = cursor(&mut v);
        assert!(!unsafe { c.write(b"abcd".as_ptr(), 0, 4, true) });
        assert!(!unsafe { c.write(ptr::null(), 0, u32::MAX, true) });
        assert_eq!(v, [0x55; 7]);
        assert_eq!(c.position, 0);
    }
    #[test]
    fn count_mode_does_not_dereference_inputs() {
        let mut c = Cursor {
            data: ptr::null_mut(),
            position: 0,
            limit: 0,
            capacity: 0,
            counting: true,
        };
        assert!(unsafe { c.write(ptr::null(), 0, 254, true) });
        assert_eq!(c.capacity, 260);
        assert!(!unsafe { c.write(ptr::null(), 0, u32::MAX, false) });
        assert!(!unsafe { c.write(ptr::null(), 0, MAX_TL + 1, true) });
        assert_eq!(c.capacity, 260);
        assert_eq!(layout(MAX_TL, true), Some((4, 16_777_220)));
    }
    #[test]
    fn alias_and_empty_compaction() {
        let mut v = *b"abcde___";
        let mut c = cursor(&mut v);
        assert!(unsafe { c.write(v.as_ptr(), 0, 5, true) });
        assert_eq!(&v, b"\x05abcde\0\0");
        unsafe { tgc_compact(&mut c) };
        assert_eq!((c.position, c.limit), (0, 8));
    }
}
