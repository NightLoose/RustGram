// SPDX-License-Identifier: GPL-2.0-or-later
//! tgnet scheduling, byte queue and acknowledgement bookkeeping.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::c_void;
use std::ptr;

// A budget lasts one scheduling pass. Preserve upstream's separate counters
// per data center and size class, including zero-cost control traffic.
pub struct Budget {
    limit: u64,
    used: BTreeMap<(u32, bool), u64>,
}
impl Budget {
    fn new(premium: bool) -> Self {
        Self {
            limit: if premium { 16 << 20 } else { 2 << 20 },
            used: BTreeMap::new(),
        }
    }
    fn admit(&mut self, dc: u32, small: bool, bytes: u32, running: bool) -> bool {
        if bytes == 0 {
            return true;
        }
        let current = self.used.entry((dc, small)).or_default();
        let new = current.saturating_add(u64::from(bytes));
        if !running && new > self.limit {
            return false;
        }
        *current = new;
        true
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_budget_new(premium: bool) -> *mut Budget {
    Box::into_raw(Box::new(Budget::new(premium)))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_budget_free(b: *mut Budget) {
    // SAFETY: sole owner is the noncopyable C++ DownloadRequestBudget.
    drop(unsafe { Box::from_raw(b) })
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_budget_admit(
    b: &mut Budget,
    dc: u32,
    small: bool,
    bytes: u32,
    running: bool,
) -> bool {
    b.admit(dc, small, bytes, running)
}

type Release = extern "C" fn(*mut c_void);
struct Chunk {
    buffer: *mut c_void,
    data: *const u8,
    len: usize,
    release: Release,
}
impl Drop for Chunk {
    fn drop(&mut self) {
        (self.release)(self.buffer);
    }
}

#[derive(Default)]
pub struct Stream(VecDeque<Chunk>);
impl Stream {
    fn discard(&mut self, mut n: usize) {
        while let Some(first) = self.0.front_mut() {
            if n < first.len {
                first.data = first.data.wrapping_add(n);
                first.len -= n;
                return;
            }
            n -= first.len;
            self.0.pop_front();
        }
    }
    // SAFETY: the caller passes a distinct writable region of at least len bytes.
    // The queued bytes remain owned by the queue until their release callback.
    unsafe fn peek(&self, out: *mut u8, len: usize) -> usize {
        if out.is_null() {
            return 0;
        }
        let mut written = 0;
        for chunk in &self.0 {
            let n = chunk.len.min(len - written);
            if n == 0 {
                break;
            }
            unsafe { ptr::copy_nonoverlapping(chunk.data, out.add(written), n) };
            written += n;
        }
        written
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_stream_new() -> *mut Stream {
    Box::into_raw(Box::default())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_stream_free(s: *mut Stream) {
    // SAFETY: called once by the owning ByteStream. Drops any unsent chunks.
    drop(unsafe { Box::from_raw(s) })
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_stream_push(
    s: &mut Stream,
    buffer: *mut c_void,
    data: *const u8,
    len: u32,
    release: Release,
) {
    if len == 0 || data.is_null() {
        release(buffer);
        return;
    }
    s.0.push_back(Chunk {
        buffer,
        data,
        len: len as usize,
        release,
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_stream_pending(s: &Stream) -> bool {
    !s.0.is_empty()
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_stream_consume(s: &mut Stream, n: u32) {
    s.discard(n as usize)
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_stream_clear(s: &mut Stream) {
    s.0.clear()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_stream_peek(s: &Stream, out: *mut u8, len: u32) -> u32 {
    unsafe { s.peek(out, len as usize) as u32 }
}

#[derive(Default)]
pub struct Messages {
    sequence: u32,
    lower_bound: Option<i64>,
    seen: BTreeSet<i64>,
    changes: BTreeSet<i64>,
    pending: Vec<i64>,
    pending_ids: BTreeSet<i64>,
}
impl Messages {
    fn status(&self, id: i64) -> i32 {
        if id & 1 == 0 {
            1
        } else if self.lower_bound.is_some_and(|min| id < min) {
            2
        } else {
            i32::from(self.seen.contains(&id))
        }
    }
    fn remember(&mut self, id: i64) {
        if self.seen.len() > 300 {
            for _ in 0..100 {
                self.seen.pop_first();
            }
            self.lower_bound = self.seen.first().copied();
        }
        self.seen.insert(id);
    }
    fn confirm(&mut self, id: i64) {
        if self.pending_ids.insert(id) {
            self.pending.push(id)
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_messages_new() -> *mut Messages {
    Box::into_raw(Box::default())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_messages_free(s: *mut Messages) {
    // SAFETY: called once by ConnectionSession's destructor.
    drop(unsafe { Box::from_raw(s) })
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_messages_reset(s: &mut Messages) {
    *s = Messages::default()
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_messages_sequence(s: &mut Messages, increment: bool) -> u32 {
    let n = s.sequence;
    s.sequence = n.wrapping_add(u32::from(increment));
    n.wrapping_mul(2) | u32::from(increment)
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_messages_status(s: &Messages, id: i64) -> i32 {
    s.status(id)
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_messages_seen(s: &mut Messages, id: i64) {
    s.remember(id)
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_messages_confirm(s: &mut Messages, id: i64) {
    s.confirm(id)
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_messages_changed(s: &Messages, id: i64) -> bool {
    s.changes.contains(&id)
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_messages_record_change(s: &mut Messages, id: i64) {
    s.changes.insert(id);
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_messages_count(s: &Messages) -> usize {
    s.pending.len()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn tgc_messages_drain(s: &mut Messages, out: *mut i64, len: usize) -> bool {
    if len != s.pending.len() || out.is_null() {
        return false;
    }
    // SAFETY: msg_ids was resized to exactly len by the sole caller.
    unsafe { ptr::copy_nonoverlapping(s.pending.as_ptr(), out, len) };
    s.pending.clear();
    s.pending_ids.clear();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_budgets_and_control() {
        let mut b = Budget::new(false);
        assert!(b.admit(1, false, 2 << 20, false));
        assert!(!b.admit(1, false, 1, false));
        assert!(b.admit(1, true, 1, false));
        assert!(b.admit(2, false, 1, false));
        assert!(b.admit(1, false, u32::MAX, true));
        assert!(b.admit(1, false, 0, false));
        assert!(!b.admit(1, false, u32::MAX, false));
        assert!(Budget::new(true).admit(1, false, 16 << 20, false));
    }
    #[test]
    fn stream_partial_send_and_cleanup() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static FREED: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn release(_: *mut c_void) {
            FREED.fetch_add(1, Ordering::Relaxed);
        }
        let mut s = Stream::default();
        for v in [b"abc".as_slice(), b"", b"defg", b"h"] {
            tgc_stream_push(&mut s, ptr::null_mut(), v.as_ptr(), v.len() as u32, release);
        }
        let mut out = [0; 5];
        for _ in 0..2 {
            assert_eq!(unsafe { s.peek(out.as_mut_ptr(), 5) }, 5);
            assert_eq!(&out, b"abcde");
        }
        s.discard(4);
        assert_eq!(FREED.load(Ordering::Relaxed), 2);
        assert_eq!(unsafe { s.peek(out.as_mut_ptr(), 5) }, 4);
        assert_eq!(&out[..4], b"efgh");
        s.discard(3);
        drop(s);
        assert_eq!(FREED.load(Ordering::Relaxed), 4);
    }
    #[test]
    fn reset_forgets_old_window() {
        let mut m = Messages::default();
        for i in 0..302 {
            m.remember(2 * i + 1);
        }
        assert_eq!(m.status(1), 2);
        assert_eq!(m.status(201), 1);
        assert_eq!(m.status(2), 1);
        assert_eq!(m.status(605), 0);
        tgc_messages_reset(&mut m);
        assert_eq!(m.status(1), 0);
    }
    #[test]
    fn ack_order_duplicate_and_short_destination() {
        let mut m = Messages::default();
        for n in [7, 3, 7, 9, 3] {
            m.confirm(n)
        }
        let mut dst = [0; 3];
        assert!(!unsafe { tgc_messages_drain(&mut m, dst.as_mut_ptr(), 2) });
        assert!(unsafe { tgc_messages_drain(&mut m, dst.as_mut_ptr(), 3) });
        assert_eq!(dst, [7, 3, 9]);
        assert_eq!(m.pending.len(), 0);
        m.confirm(7);
        assert_eq!(m.pending, [7]);
        let seq = [true, false, false, true].map(|i| tgc_messages_sequence(&mut m, i));
        assert_eq!(seq, [1, 2, 2, 3]);
    }
}
