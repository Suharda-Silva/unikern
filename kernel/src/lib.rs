#![no_std]

extern crate alloc;

mod allocator;
mod capabilities;
mod console;
mod message;
mod module;
mod scheduler;
mod shell;

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ABI_VERSION: u32 = 3;
pub const BOOT_MAGIC: u32 = 0x554E_494B;
pub const SECURITY_CAPABILITY: u32 = 1;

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
    console::write_fmt(format_args!("UniKern {}\n", VERSION));
    console::write_str("UnicornOS browser kernel\n");
    console::write_str("----------------------------------------\n");
    console::write_str("boot: ok\n");
    console::write_str("arch: wasm32\n");
    console::write_fmt(format_args!("abi: {}\n", ABI_VERSION));
    console::write_str("modules: registry online, workers isolated\n");
    console::write_str("security: capability mode, deny by default\n\n");
    console::write_str("Type 'help' for commands.\n> ");

    scheduler::init();
    capabilities::init();
    module::init();

    BOOT_MAGIC
}

#[no_mangle]
pub extern "C" fn unikern_abi_version() -> u32 { ABI_VERSION }

#[no_mangle]
pub extern "C" fn unikern_tick() -> u64 {
    let seconds = UPTIME_SECONDS.fetch_add(1, Ordering::Relaxed) + 1;
    scheduler::tick(seconds);
    seconds
}

#[no_mangle]
pub extern "C" fn unikern_input_ptr() -> *mut u8 { console::input_ptr() }

#[no_mangle]
pub extern "C" fn unikern_command(len: usize) -> u32 {
    console::clear();
    let command = unsafe { console::read_input(len) };
    let status = shell::execute(command);
    console::write_str("\n> ");
    status
}

#[no_mangle]
pub extern "C" fn unikern_output_ptr() -> *const u8 { console::output_ptr() }

#[no_mangle]
pub extern "C" fn unikern_output_len() -> usize { console::output_len() }

#[no_mangle]
pub extern "C" fn unikern_module_count() -> u32 { module::count() as u32 }

#[no_mangle]
pub extern "C" fn unikern_module_state(index: u32) -> u32 {
    module::get(index as usize)
        .map(|entry| module::state_code(entry.state))
        .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn unikern_module_crashes(index: u32) -> u32 {
    module::get(index as usize).map(|entry| entry.crashes).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn unikern_module_caps(index: u32) -> u32 {
    module::get(index as usize).map(|entry| entry.capabilities).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn unikern_module_name_ptr(index: u32) -> *const u8 {
    module::get(index as usize)
        .map(|entry| entry.name.as_ptr())
        .unwrap_or(core::ptr::null())
}

#[no_mangle]
pub extern "C" fn unikern_module_name_len(index: u32) -> usize {
    module::get(index as usize).map(|entry| entry.name.len()).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn unikern_event_count() -> u32 { module::events() as u32 }

#[no_mangle]
pub extern "C" fn unikern_event_module(index: u32) -> u32 {
    module::event(index as usize).map(|entry| entry.module_id).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn unikern_event_code(index: u32) -> u32 {
    module::event(index as usize).map(|entry| entry.code).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn unikern_security_mode() -> u32 { SECURITY_CAPABILITY }

#[no_mangle]
pub extern "C" fn unikern_capability_mask() -> u32 { capabilities::mask() }

#[no_mangle]
pub extern "C" fn unikern_module_event(id: u32, state: u32) -> u32 {
    let state = match state {
        0 => module::ModuleState::Stopped,
        1 => module::ModuleState::Running,
        2 => module::ModuleState::Crashed,
        3 => module::ModuleState::Suspended,
        _ => return 0,
    };
    if module::set_state(id, state) { 1 } else { 0 }
}

#[no_mangle]
pub extern "C" fn unikern_pending_action() -> u32 { module::pending_action() }

#[no_mangle]
pub extern "C" fn unikern_pending_module() -> u32 { module::pending_module() }

#[no_mangle]
pub extern "C" fn unikern_clear_action() { module::clear_action() }

#[no_mangle]
pub extern "C" fn unikern_ipc_send(from: u32, to: u32, kind: u32, payload: u32) -> u32 {
    let message = message::Message { from, to, kind, payload: payload as u64 };
    if message::send_authorized(message) { 1 } else { 0 }
}
