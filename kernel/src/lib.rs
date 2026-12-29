#![no_std]

extern crate alloc;

mod allocator;
mod capabilities;
mod console;
mod message;
mod scheduler;
mod shell;

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const VERSION: &str = "0.1.0";
pub const ABI_VERSION: u32 = 1;
pub const BOOT_MAGIC: u32 = 0x554E_494B; // UNIK

static BOOTED: AtomicBool = AtomicBool::new(false);
static UPTIME_SECONDS: AtomicU64 = AtomicU64::new(0);

#[global_allocator]
static ALLOCATOR: allocator::BumpAlloc = allocator::BumpAlloc;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    console::clear();
    console::write_str("\n[KERNEL PANIC]\n");
    if let Some(location) = info.location() {
        console::write_fmt(format_args!(
            "at {}:{}:{}\n",
            location.file(),
            location.line(),
            location.column()
        ));
    }
    console::write_str("System halted. Reload the page to reboot.\n");
    core::arch::wasm32::unreachable()
}

#[no_mangle]
pub extern "C" fn unikern_init() -> u32 {
    if BOOTED.swap(true, Ordering::SeqCst) {
        return BOOT_MAGIC;
    }

    console::clear();
    console::write_str("UniKern 0.1.0\n");
    console::write_str("UnicornOS browser kernel\n");
    console::write_str("----------------------------------------\n");
    console::write_str("boot: ok\n");
    console::write_str("arch: wasm32\n");
    console::write_str("abi: 1\n");
    console::write_str("security: capability mode, deny by default\n");
    console::write_str("task-manager: external (unicornos)\n\n");
    console::write_str("Type 'help' for commands.\n> ");

    scheduler::init();
    capabilities::init();

    BOOT_MAGIC
}

#[no_mangle]
pub extern "C" fn unikern_tick() -> u64 {
    let seconds = UPTIME_SECONDS.fetch_add(1, Ordering::Relaxed) + 1;
    scheduler::tick(seconds);
    seconds
}

#[no_mangle]
pub extern "C" fn unikern_input_ptr() -> *mut u8 {
    console::input_ptr()
}

#[no_mangle]
pub extern "C" fn unikern_command(len: usize) -> u32 {
    console::clear();
    let command = unsafe { console::read_input(len) };
    let status = shell::execute(command);
    console::write_str("\n> ");
    status
}

#[no_mangle]
pub extern "C" fn unikern_output_ptr() -> *const u8 {
    console::output_ptr()
}

#[no_mangle]
pub extern "C" fn unikern_output_len() -> usize {
    console::output_len()
}
