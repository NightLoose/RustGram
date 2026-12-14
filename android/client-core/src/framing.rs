// SPDX-License-Identifier: GPL-2.0-or-later
//! MTProto transport framing only. The Android client still handles all
//! cryptographic operations. Only fragmented packets require an allocation.
const ABRIDGED: u8 = 0;
const INTERMEDIATE: u8 = 1;
const PADDED: u8 = 2;
const TLS: u8 = 3;
const MAX_BODY: usize = 2 * 1024 * 1024;
const WAIT: u32 = 0;
const DIRECT: u32 = 1;
const ASSEMBLED: u32 = 2;
const ACK: u32 = 3;
const INVALID: u32 = 4;

#[repr(C)]
#[derive(Debug, Default, PartialEq)]
pub struct Prefix {
    bytes: [u8; 4],
    width: u32,
    padding: u32,
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_prefix(
    mode: u8,
    len: u32,
    quick_ack: bool,
    encrypted: bool,
    random: u32,
) -> Prefix {
    if len == 0 || len as usize > MAX_BODY || mode > TLS || (mode <= INTERMEDIATE && len % 4 != 0) {
        return Prefix::default();
    }
    if mode == ABRIDGED {
        let words = len / 4;
        let (head, width) = if words < 127 {
            (words, 1)
        } else {
            ((words << 8) | 127, 4)
        };
        return Prefix {
            bytes: (head | if quick_ack { 128 } else { 0 }).to_le_bytes(),
            width,
            padding: 0,
        };
    }
    // Only the padded transports use random padding. Entropy is provided
    // by the same RAND_bytes call as in the upstream transport.
    let padding = match mode {
        PADDED | TLS if encrypted => random % 16,
        PADDED | TLS => random % 257,
        _ => 0,
    };
    let header = (len + padding) | if quick_ack { 1 << 31 } else { 0 };
    Prefix {
        bytes: header.to_le_bytes(),
        width: 4,
        padding,
    }
}

#[derive(Default)]
pub struct Decoder {
    partial: Vec<u8>,
    emitted: bool,
}

#[repr(C)]
#[derive(Default, Debug)]
pub struct Frame {
    kind: u32,
    used: u32,
    offset: u32,
    value: u32, // payload size or ack id
    data: *const u8,
}

enum Header {
    Need(usize),
    Ack(u32),
    Body(usize, usize),
    Invalid,
}

fn header(mode: u8, data: &[u8]) -> Header {
    if mode > TLS {
        return Header::Invalid;
    }
    if mode == ABRIDGED {
        let Some(&first) = data.first() else {
            return Header::Need(1);
        };
        if first < 127 {
            return if first == 0 {
                Header::Invalid
            } else {
                Header::Body(1, usize::from(first) * 4)
            };
        }
    }
    let Some(&word) = data.first_chunk::<4>() else {
        return Header::Need(4);
    };
    let raw = u32::from_le_bytes(word);
    let len = if mode == ABRIDGED {
        if word[0] & 128 != 0 {
            return Header::Ack(u32::from_be_bytes(word) & 0x7fff_ffff);
        }
        (raw >> 8) * 4
    } else {
        if raw & (1 << 31) != 0 {
            return Header::Ack(raw & 0x7fff_ffff);
        }
        raw
    };
    if len == 0 || len as usize > MAX_BODY || (mode <= INTERMEDIATE && len % 4 != 0) {
        return Header::Invalid;
    }
    Header::Body(4, len as usize)
}

impl Decoder {
    fn next(&mut self, mode: u8, src: &[u8]) -> Frame {
        if self.emitted {
            self.partial.clear();
            if self.partial.capacity() > 64 * 1024 {
                self.partial = Vec::new();
            }
            self.emitted = false;
        }
        let mut used = 0;
        loop {
            let direct = self.partial.is_empty();
            let available = if direct { src } else { self.partial.as_slice() };
            let target = match header(mode, available) {
                Header::Need(n) => n,
                Header::Invalid => {
                    return Frame {
                        kind: INVALID,
                        ..Frame::default()
                    };
                }
                Header::Ack(id) => {
                    self.emitted = !direct;
                    return Frame {
                        kind: ACK,
                        value: id,
                        used: if direct { 4 } else { used as u32 },
                        ..Frame::default()
                    };
                }
                Header::Body(offset, len) => {
                    if available.len() >= offset + len {
                        self.emitted = !direct;
                        return Frame {
                            kind: if direct { DIRECT } else { ASSEMBLED },
                            used: if direct {
                                (offset + len) as u32
                            } else {
                                used as u32
                            },
                            offset: offset as u32,
                            value: len as u32,
                            data: if direct {
                                std::ptr::null()
                            } else {
                                available.as_ptr()
                            },
                        };
                    }
                    offset + len
                }
            };
            // A header split at byte 1, 2 or 3 never consumes bytes from
            // the next record. Never reserve memory based on unvalidated input.
            let n = (target - self.partial.len()).min(src.len() - used);
            self.partial.extend_from_slice(&src[used..used + n]);
            used += n;
            if self.partial.len() < target {
                return Frame {
                    kind: WAIT,
                    used: used as u32,
                    ..Frame::default()
                };
            }
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_decoder_new() -> *mut Decoder {
    Box::into_raw(Box::default())
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_decoder_free(ptr: *mut Decoder) {
    if !ptr.is_null() {
        drop(unsafe { Box::from_raw(ptr) })
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_decoder_reset(decoder: &mut Decoder) {
    *decoder = Decoder::default();
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tgc_decode(
    decoder: &mut Decoder,
    mode: u8,
    src: *const u8,
    size: u32,
) -> Frame {
    if src.is_null() || size == 0 || size as usize > MAX_BODY {
        return Frame {
            kind: INVALID,
            ..Frame::default()
        };
    }
    // SAFETY: caller owns at least size readable bytes through return.
    decoder.next(mode, unsafe {
        std::slice::from_raw_parts(src, size as usize)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(mode: u8, len: u32) -> Vec<u8> {
        let prefix = tgc_prefix(mode, len, false, true, 7);
        let mut p = prefix.bytes[..prefix.width as usize].to_vec();
        p.extend((0..len + prefix.padding).map(|i| (i % 253) as u8));
        p
    }
    #[test]
    fn telegram_wire_vectors() {
        for (len, bytes) in [
            (4, vec![1]),
            (504, vec![126]),
            (508, vec![127, 127, 0, 0]),
            (1024, vec![127, 0, 1, 0]),
        ] {
            let p = tgc_prefix(0, len, false, true, 0);
            assert_eq!(p.bytes[..p.width as usize], bytes);
            assert_eq!(tgc_prefix(0, len, true, true, 0).bytes[0], bytes[0] | 128);
        }
        assert_eq!(tgc_prefix(1, 508, true, true, 0).bytes, [0xfc, 1, 0, 128]);
        assert_eq!(tgc_prefix(2, 508, false, true, 31).bytes, [11, 2, 0, 0]);
        assert_eq!(tgc_prefix(3, 508, false, false, 256).padding, 256);
    }
    #[test]
    fn every_header_and_body_split() {
        for mode in 0..=3 {
            for size in [4, 504, 508, 1024] {
                let pkt = packet(mode, size);
                for cut in 1..pkt.len() {
                    let mut d = Decoder::default();
                    let first = d.next(mode, &pkt[..cut]);
                    assert_eq!((first.kind, first.used), (WAIT, cut as u32));
                    let tail = d.next(mode, &pkt[cut..]);
                    assert_eq!(tail.kind, ASSEMBLED);
                    assert_eq!(tail.used as usize, pkt.len() - cut);
                    assert_eq!((tail.offset + tail.value) as usize, pkt.len());
                    assert_eq!(d.partial, pkt);
                    assert_eq!(d.next(mode, &pkt).kind, DIRECT);
                }
            }
        }
    }
    #[test]
    fn fragmented_ack_and_two_coalesced_messages() {
        for mode in 0..=3 {
            let ack = if mode == 0 {
                0x81234567u32.to_be_bytes()
            } else {
                0x81234567u32.to_le_bytes()
            };
            let p = packet(mode, 128);
            let bytes = [&ack[..], &p, &p].concat();
            for cut in 0..4 {
                let mut d = Decoder::default();
                if cut > 0 {
                    assert_eq!(d.next(mode, &bytes[..cut]).kind, WAIT);
                }
                let a = d.next(mode, &bytes[cut..]);
                assert_eq!((a.kind, a.value, a.used), (ACK, 0x1234567, 4 - cut as u32));
                let f = d.next(mode, &bytes[cut + a.used as usize..]);
                assert_eq!((f.kind, f.used), (DIRECT, p.len() as u32));
                assert_eq!(d.next(mode, &bytes[4 + p.len()..]).kind, DIRECT);
            }
        }
    }
    #[test]
    fn length_limits_reset_and_invalid_input() {
        let mut d = Decoder::default();
        for (mode, header) in [
            (0, [0, 0, 0, 0]),
            (0, [127, 1, 0, 8]),
            (1, [5, 0, 0, 0]),
            (2, [1, 0, 32, 0]),
            (4, [4, 0, 0, 0]),
        ] {
            assert_eq!(d.next(mode, &header).kind, INVALID);
        }
        assert_eq!(d.next(0, &[127, 0, 0, 8]).kind, WAIT);
        assert_eq!(d.partial.len(), 4);
        tgc_decoder_reset(&mut d);
        assert_eq!(d.next(0, &[1, 1, 2, 3, 4]).kind, DIRECT);
    }
    #[test]
    fn single_byte_delivery() {
        let mut d = Decoder::default();
        for mode in 0..=3 {
            let data = packet(mode, 2048);
            for (i, b) in data.iter().enumerate() {
                let f = d.next(mode, std::slice::from_ref(b));
                assert_eq!(f.used, 1);
                assert_eq!(f.kind, if i + 1 == data.len() { ASSEMBLED } else { WAIT });
            }
            assert_eq!(d.partial, data);
        }
    }
}
