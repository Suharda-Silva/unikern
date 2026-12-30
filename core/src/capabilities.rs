use core::sync::atomic::{AtomicU32, Ordering};

pub const CAP_LOG: u32 = 1 << 0;
pub const CAP_CLOCK: u32 = 1 << 1;
pub const CAP_CONSOLE: u32 = 1 << 2;
pub const CAP_MEMORY: u32 = 1 << 3;
pub const CAP_IPC: u32 = 1 << 4;
pub const CAP_MODULE: u32 = 1 << 5;

pub const CAP_ALL: u32 = CAP_LOG | CAP_CLOCK | CAP_CONSOLE | CAP_MEMORY | CAP_IPC | CAP_MODULE;

/// Rights held by the trusted browser host and terminal principal.
///
/// This is not a module mask. Modules receive only the rights declared in
/// their registry entry and manifest. The host is trusted to mediate module
/// lifecycle and IPC until per-module channels arrive in the host-worker
/// milestone; that trust boundary is documented in `docs/THREAT_MODEL.md`.
pub const SYSTEM_MASK: u32 = CAP_ALL;

static RUNTIME_SYSTEM_MASK: AtomicU32 = AtomicU32::new(0);

pub fn init() {
    RUNTIME_SYSTEM_MASK.store(SYSTEM_MASK, Ordering::SeqCst);
}

pub fn system_mask() -> u32 {
    RUNTIME_SYSTEM_MASK.load(Ordering::Relaxed)
}

pub const fn has(mask: u32, capability: u32) -> bool {
    capability != 0 && mask & capability == capability
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_capability_is_never_granted() {
        assert!(!has(CAP_ALL, 0));
    }

    #[test]
    fn capability_check_requires_every_bit() {
        assert!(has(CAP_LOG | CAP_CLOCK, CAP_LOG));
        assert!(!has(CAP_LOG, CAP_LOG | CAP_CLOCK));
    }
}
