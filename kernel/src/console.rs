use core::cell::UnsafeCell;
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub const OUTPUT_CAPACITY: usize = 8192;
pub const INPUT_CAPACITY: usize = 512;

struct Buffer<const N: usize>(UnsafeCell<[u8; N]>);

// Safety: the browser host serialises ABI calls and owns the input buffer
// only between unikern_input_ptr and unikern_command. Other adapters must
// provide equivalent serialisation.
unsafe impl<const N: usize> Sync for Buffer<N> {}

static OUTPUT: Buffer<OUTPUT_CAPACITY> = Buffer(UnsafeCell::new([0; OUTPUT_CAPACITY]));
static INPUT: Buffer<INPUT_CAPACITY> = Buffer(UnsafeCell::new([0; INPUT_CAPACITY]));
static OUTPUT_LEN: AtomicUsize = AtomicUsize::new(0);
static OUTPUT_TRUNCATED: AtomicBool = AtomicBool::new(false);

struct Output;

impl Write for Output {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        write_str(value);
        Ok(())
    }
}

pub fn clear() {
    OUTPUT_LEN.store(0, Ordering::SeqCst);
    OUTPUT_TRUNCATED.store(false, Ordering::SeqCst);
}

pub fn write_str(value: &str) {
    let bytes = value.as_bytes();
    let current = OUTPUT_LEN.load(Ordering::SeqCst);
    let remaining = OUTPUT_CAPACITY.saturating_sub(current);
    let count = bytes.len().min(remaining);
    if count < bytes.len() {
        OUTPUT_TRUNCATED.store(true, Ordering::SeqCst);
    }
    if count == 0 {
        return;
    }
    // Safety: current + count is bounded by OUTPUT_CAPACITY, and host calls
    // are serialised as described on Buffer.
    unsafe {
        core::ptr::copy_nonoverlapping(
            bytes.as_ptr(),
            (*OUTPUT.0.get()).as_mut_ptr().add(current),
            count,
        );
    }
    OUTPUT_LEN.store(current + count, Ordering::SeqCst);
}

pub fn write_fmt(args: fmt::Arguments<'_>) {
    let _ = Output.write_fmt(args);
}

pub fn output_ptr() -> *const u8 {
    // Safety: returning the address only; the host reads output_len bytes.
    unsafe { (*OUTPUT.0.get()).as_ptr() }
}

pub fn output_len() -> usize {
    OUTPUT_LEN.load(Ordering::SeqCst)
}

pub fn output_truncated() -> bool {
    OUTPUT_TRUNCATED.load(Ordering::SeqCst)
}

pub fn input_ptr() -> *mut u8 {
    // Safety: returning the address only; the host may write at most
    // INPUT_CAPACITY bytes before calling unikern_command.
    unsafe { (*INPUT.0.get()).as_mut_ptr() }
}

pub const fn input_capacity() -> usize {
    INPUT_CAPACITY
}

/// Read a command previously written by the host.
///
/// Returns `None` for an overlong length or invalid UTF-8. The host must
/// enforce the same limit before writing, because the kernel cannot undo a
/// host write past the buffer.
pub fn read_input(len: usize) -> Option<&'static str> {
    if len > INPUT_CAPACITY {
        return None;
    }
    // Safety: len is bounded by INPUT_CAPACITY and host calls are serialised.
    // The returned reference is used only during unikern_command.
    let slice = unsafe { core::slice::from_raw_parts((*INPUT.0.get()).as_ptr(), len) };
    core::str::from_utf8(slice).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_capacity_is_explicit() {
        assert_eq!(input_capacity(), 512);
        assert!(read_input(INPUT_CAPACITY + 1).is_none());
    }
}
