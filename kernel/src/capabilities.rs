use core::sync::atomic::{AtomicU32, Ordering};

pub const CAP_LOG: u32 = 1 << 0;
pub const CAP_CLOCK: u32 = 1 << 1;
pub const CAP_CONSOLE: u32 = 1 << 2;
pub const CAP_MEMORY: u32 = 1 << 3;

static MASK: AtomicU32 = AtomicU32::new(0);

pub fn init() { MASK.store(CAP_LOG | CAP_CLOCK | CAP_CONSOLE | CAP_MEMORY, Ordering::SeqCst); }
pub fn mask() -> u32 { MASK.load(Ordering::Relaxed) }
pub fn has(capability: u32) -> bool { mask() & capability == capability }
pub fn revoke(capability: u32) { MASK.fetch_and(!capability, Ordering::SeqCst); }
