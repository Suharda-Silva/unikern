use core::fmt::{self, Write};

const OUTPUT_CAPACITY: usize = 8192;
const INPUT_CAPACITY: usize = 512;

static mut OUTPUT: [u8; OUTPUT_CAPACITY] = [0; OUTPUT_CAPACITY];
static mut OUTPUT_LEN: usize = 0;
static mut INPUT: [u8; INPUT_CAPACITY] = [0; INPUT_CAPACITY];

struct Output;

impl Write for Output {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        write_str(value);
        Ok(())
    }
}

pub fn clear() {
    unsafe { OUTPUT_LEN = 0; }
}

pub fn write_str(value: &str) {
    let bytes = value.as_bytes();
    unsafe {
        let remaining = OUTPUT_CAPACITY.saturating_sub(OUTPUT_LEN);
        let count = bytes.len().min(remaining);
        if count == 0 { return; }
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), OUTPUT.as_mut_ptr().add(OUTPUT_LEN), count);
        OUTPUT_LEN += count;
    }
}

pub fn write_fmt(args: fmt::Arguments<'_>) {
    let _ = Output.write_fmt(args);
}

pub fn output_ptr() -> *const u8 { unsafe { OUTPUT.as_ptr() } }
pub fn output_len() -> usize { unsafe { OUTPUT_LEN } }
pub fn input_ptr() -> *mut u8 { unsafe { INPUT.as_mut_ptr() } }

pub unsafe fn read_input(len: usize) -> &'static str {
    let count = len.min(INPUT_CAPACITY);
    let slice = core::slice::from_raw_parts(INPUT.as_ptr(), count);
    core::str::from_utf8(slice).unwrap_or("")
}
