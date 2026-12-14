// SPDX-License-Identifier: GPL-2.0-or-later
//! Process-wide FIFO cache of tgnet buffers. Each capacity class has its own
//! lock. Creation, Java bookkeeping and deletion are always outside that lock.
use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr;
use std::sync::Mutex;

const CAPACITIES: [u32; 7] = [8, 128, 1224, 4296, 16584, 40000, 160000];
const LIMITS: [usize; 7] = [80, 80, 10, 10, 10, 10, 10];
struct Slot(*mut c_void);
// SAFETY: a slot represents sole ownership of an idle NativeByteBuffer.
// The C++ owner gives up access at put, and reacquires it after take.
// Its storage is native or held through a JNI global reference. No local
// JNI environments or references are retained or shared between threads.
unsafe impl Send for Slot {}
type Queues = [Mutex<VecDeque<Slot>>; 7];
const fn empty() -> Queues {
    [const { Mutex::new(VecDeque::new()) }; 7]
}
// Same lifetime as the Android process. Never call the JVM from a static destructor.
static CACHE: Queues = empty();
#[repr(C)]
pub struct Loan {
    buffer: *mut c_void,
    capacity: u32,
}

fn take(cache: &Queues, bytes: u32) -> Loan {
    let index = CAPACITIES.partition_point(|&n| n < bytes);
    if index == CAPACITIES.len() {
        return Loan {
            buffer: ptr::null_mut(),
            capacity: bytes,
        };
    }
    let mut q = cache[index].lock().unwrap_or_else(|e| e.into_inner());
    Loan {
        capacity: CAPACITIES[index],
        buffer: q.pop_front().map_or(ptr::null_mut(), |v| v.0),
    }
}

fn recycle(cache: &Queues, buffer: *mut c_void, cap: u32) -> bool {
    let Ok(i) = CAPACITIES.binary_search(&cap) else {
        return false;
    };
    if buffer.is_null() {
        return false;
    }
    let mut q = cache[i].lock().unwrap_or_else(|e| e.into_inner());
    if q.len() >= LIMITS[i] {
        return false;
    }
    q.push_back(Slot(buffer));
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn tgc_pool_take(bytes: u32) -> Loan {
    take(&CACHE, bytes)
}
#[unsafe(no_mangle)]
pub extern "C" fn tgc_pool_recycle(buffer: *mut c_void, capacity: u32) -> bool {
    recycle(&CACHE, buffer, capacity)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn size_classes_limits_and_order() {
        let q = empty();
        let mut handles = [0u8; 81];
        for (i, cap) in CAPACITIES.into_iter().enumerate() {
            let first = if i == 0 { 0 } else { CAPACITIES[i - 1] + 1 };
            let loan = take(&q, first);
            assert_eq!(loan.capacity, cap);
            assert!(loan.buffer.is_null());
            for (j, b) in handles.iter_mut().enumerate() {
                assert_eq!(recycle(&q, ptr::from_mut(b).cast(), cap), j < LIMITS[i]);
            }
            for b in &mut handles[..LIMITS[i]] {
                assert_eq!(take(&q, cap).buffer, ptr::from_mut(b).cast());
            }
            assert!(take(&q, cap).buffer.is_null());
        }
        assert_eq!(take(&q, 160001).capacity, 160001);
        assert!(!recycle(&q, ptr::null_mut(), 128));
    }
    #[test]
    fn concurrent_borrows_do_not_duplicate_buffers() {
        let q = empty();
        let mut values = [0u32; 8];
        for x in &mut values {
            assert!(recycle(&q, ptr::from_mut(x).cast(), 128));
        }
        std::thread::scope(|s| {
            for _ in 0..8 {
                let queues = &q;
                s.spawn(move || {
                    for _ in 0..2000 {
                        let v = take(queues, 16);
                        assert!(!v.buffer.is_null());
                        // SAFETY: each slot is taken by precisely one active worker.
                        unsafe {
                            *v.buffer.cast::<u32>() += 1;
                        }
                        assert!(recycle(queues, v.buffer, 128));
                    }
                });
            }
        });
        for _ in 0..8 {
            assert!(!take(&q, 128).buffer.is_null());
        }
        assert_eq!(values.iter().sum::<u32>(), 16000);
    }
}
