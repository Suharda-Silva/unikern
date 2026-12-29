use crate::capabilities::{self, CAP_IPC};
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

const QUEUE_CAPACITY: usize = 32;

#[derive(Clone, Copy)]
pub struct Message { pub from: u32, pub to: u32, pub kind: u32, pub payload: u64 }

static mut QUEUE: [Message; QUEUE_CAPACITY] = [Message { from: 0, to: 0, kind: 0, payload: 0 }; QUEUE_CAPACITY];
static HEAD: AtomicU32 = AtomicU32::new(0);
static TAIL: AtomicU32 = AtomicU32::new(0);
static SENT: AtomicU64 = AtomicU64::new(0);
static DROPPED: AtomicU64 = AtomicU64::new(0);
static DENIED: AtomicU64 = AtomicU64::new(0);

pub fn send(message: Message) -> bool {
    let tail = TAIL.load(Ordering::Relaxed) as usize;
    let head = HEAD.load(Ordering::Acquire) as usize;
    if tail.wrapping_add(1) % QUEUE_CAPACITY == head {
        DROPPED.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    unsafe { QUEUE[tail] = message; }
    TAIL.store(((tail + 1) % QUEUE_CAPACITY) as u32, Ordering::Release);
    SENT.fetch_add(1, Ordering::Relaxed);
    true
}

pub fn send_authorized(message: Message) -> bool {
    if !capabilities::has(CAP_IPC) {
        DENIED.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    send(message)
}

pub fn counters() -> (u64, u64, u64) {
    (
        SENT.load(Ordering::Relaxed),
        DROPPED.load(Ordering::Relaxed),
        DENIED.load(Ordering::Relaxed),
    )
}
