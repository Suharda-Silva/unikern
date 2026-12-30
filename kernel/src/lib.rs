#![cfg_attr(not(test), no_std)]

#[cfg(not(test))]
extern crate alloc;

mod allocator;
mod console;
mod scheduler;
mod shell;

pub use unikern_core::{capabilities, message, module};

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ABI_VERSION: u32 = 4;
pub const BOOT_MAGIC: u32 = 0x554E_494B;
pub const SECURITY_UNKNOWN: u32 = 0;
pub const SECURITY_CAPABILITY: u32 = 1;
pub const INVALID_U32: u32 = u32::MAX;

pub const STATUS_OK: u32 = 0;
pub const STATUS_NOT_BOOTED: u32 = 1;
pub const STATUS_INVALID_INPUT: u32 = 2;

static BOOTED: AtomicBool = AtomicBool::new(false);
static UPTIME_SECONDS: AtomicU64 = AtomicU64::new(0);

#[cfg(all(not(test), target_arch = "wasm32"))]
#[global_allocator]
static ALLOCATOR: allocator::BumpAlloc = allocator::BumpAlloc;

#[cfg(all(not(test), target_arch = "wasm32"))]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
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

fn booted() -> bool {
    BOOTED.load(Ordering::SeqCst)
}

fn saturating_u32(value: u64) -> u32 {
    value.min(u32::MAX as u64) as u32
}

#[no_mangle]
pub extern "C" fn unikern_init() -> u32 {
    if BOOTED.swap(true, Ordering::SeqCst) {
        return BOOT_MAGIC;
    }

    UPTIME_SECONDS.store(0, Ordering::SeqCst);
    scheduler::init();
    capabilities::init();
    module::init();
    message::init();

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

    BOOT_MAGIC
}

#[no_mangle]
pub extern "C" fn unikern_is_booted() -> u32 {
    u32::from(booted())
}

#[no_mangle]
pub extern "C" fn unikern_abi_version() -> u32 {
    ABI_VERSION
}

#[no_mangle]
pub extern "C" fn unikern_tick() -> u64 {
    if !booted() {
        return 0;
    }
    let seconds = UPTIME_SECONDS.fetch_add(1, Ordering::Relaxed) + 1;
    scheduler::tick(seconds);
    seconds
}

#[no_mangle]
pub extern "C" fn unikern_input_ptr() -> *mut u8 {
    console::input_ptr()
}

#[no_mangle]
pub extern "C" fn unikern_input_capacity() -> usize {
    console::input_capacity()
}

#[no_mangle]
pub extern "C" fn unikern_command(len: usize) -> u32 {
    console::clear();
    if !booted() {
        console::write_str("kernel is not booted\n> ");
        return STATUS_NOT_BOOTED;
    }
    let Some(command) = console::read_input(len) else {
        console::write_str("invalid command input: too long or not UTF-8\n> ");
        return STATUS_INVALID_INPUT;
    };
    // Copy the command into a fixed local buffer before executing it, so the
    // shell never holds a reference into host-writable memory while running.
    let mut buffer = [0_u8; console::INPUT_CAPACITY];
    buffer[..command.len()].copy_from_slice(command.as_bytes());
    let command = core::str::from_utf8(&buffer[..command.len()]).unwrap_or("");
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

#[no_mangle]
pub extern "C" fn unikern_output_truncated() -> u32 {
    u32::from(console::output_truncated())
}

#[no_mangle]
pub extern "C" fn unikern_module_count() -> u32 {
    if booted() {
        module::with(|registry| registry.count() as u32)
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn unikern_module_id(index: u32) -> u32 {
    module::with(|registry| {
        registry
            .get(index as usize)
            .map(|entry| entry.id)
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_module_state(index: u32) -> u32 {
    module::with(|registry| {
        registry
            .get(index as usize)
            .map(|entry| module::state_code(entry.state))
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_module_crashes(index: u32) -> u32 {
    module::with(|registry| {
        registry
            .get(index as usize)
            .map(|entry| entry.crashes)
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_module_caps(index: u32) -> u32 {
    module::with(|registry| {
        registry
            .get(index as usize)
            .map(|entry| entry.capabilities)
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_module_startable(index: u32) -> u32 {
    module::with(|registry| {
        registry
            .get(index as usize)
            .map(|entry| u32::from(entry.startable))
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_module_name_ptr(index: u32) -> *const u8 {
    module::with(|registry| {
        registry
            .get(index as usize)
            .map(|entry| entry.name.as_ptr())
            .unwrap_or(core::ptr::null())
    })
}

#[no_mangle]
pub extern "C" fn unikern_module_name_len(index: u32) -> usize {
    module::with(|registry| {
        registry
            .get(index as usize)
            .map(|entry| entry.name.len())
            .unwrap_or(usize::MAX)
    })
}

#[no_mangle]
pub extern "C" fn unikern_event_count() -> u32 {
    module::with(|registry| registry.retained_event_count() as u32)
}

#[no_mangle]
pub extern "C" fn unikern_event_total() -> u32 {
    module::with(|registry| saturating_u32(registry.event_total()))
}

#[no_mangle]
pub extern "C" fn unikern_event_oldest_sequence() -> u32 {
    module::with(|registry| saturating_u32(registry.oldest_event_sequence()))
}

#[no_mangle]
pub extern "C" fn unikern_event_sequence(index: u32) -> u32 {
    module::with(|registry| {
        registry
            .event(index as usize)
            .map(|entry| saturating_u32(entry.sequence))
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_event_module(index: u32) -> u32 {
    module::with(|registry| {
        registry
            .event(index as usize)
            .map(|entry| entry.module_id)
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_event_code(index: u32) -> u32 {
    module::with(|registry| {
        registry
            .event(index as usize)
            .map(|entry| entry.code)
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_security_mode() -> u32 {
    if booted() {
        SECURITY_CAPABILITY
    } else {
        SECURITY_UNKNOWN
    }
}

#[no_mangle]
pub extern "C" fn unikern_capability_mask() -> u32 {
    capabilities::system_mask()
}

#[no_mangle]
pub extern "C" fn unikern_module_event(id: u32, state: u32) -> u32 {
    if !booted() {
        return STATUS_NOT_BOOTED;
    }
    let Some(state) = module::state_from_code(state) else {
        return STATUS_INVALID_INPUT;
    };
    match module::with(|registry| registry.set_state(id, state)) {
        Ok(()) => STATUS_OK,
        Err(error) => error.code(),
    }
}

#[no_mangle]
pub extern "C" fn unikern_pending_action() -> u32 {
    module::with(|registry| shell::action_code(registry.pending_action().kind))
}

#[no_mangle]
pub extern "C" fn unikern_pending_module() -> u32 {
    module::with(|registry| {
        let action = registry.pending_action();
        if action.kind == module::ActionKind::None {
            0
        } else {
            action.module_id
        }
    })
}

#[no_mangle]
pub extern "C" fn unikern_pending_action_count() -> u32 {
    module::with(|registry| registry.pending_action_count() as u32)
}

#[no_mangle]
pub extern "C" fn unikern_clear_action() {
    module::with(|registry| registry.clear_action());
}

#[no_mangle]
pub extern "C" fn unikern_ipc_send(from: u32, to: u32, kind: u32, payload: u32) -> u32 {
    if !booted() {
        return STATUS_NOT_BOOTED;
    }
    let (sender_capabilities, recipient_exists) = module::with(|registry| {
        let sender = (0..registry.count())
            .filter_map(|index| registry.get(index))
            .find(|entry| entry.id == from)
            .map(|entry| entry.capabilities);
        let recipient = (0..registry.count())
            .filter_map(|index| registry.get(index))
            .any(|entry| entry.id == to);
        (sender, recipient)
    });
    let message = message::Message {
        from,
        to,
        kind,
        payload,
    };
    match message::with(|queue| {
        queue.send_authorized(message, sender_capabilities, recipient_exists)
    }) {
        Ok(()) => STATUS_OK,
        Err(error) => error.code(),
    }
}

#[no_mangle]
pub extern "C" fn unikern_ipc_receive(to: u32) -> u32 {
    if !booted() {
        return STATUS_NOT_BOOTED;
    }
    match message::with(|queue| queue.receive(to)) {
        Ok(_) => STATUS_OK,
        Err(error) => error.code(),
    }
}

#[no_mangle]
pub extern "C" fn unikern_ipc_received_from() -> u32 {
    message::with(|queue| {
        queue
            .last_received()
            .map(|entry| entry.from)
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_ipc_received_kind() -> u32 {
    message::with(|queue| {
        queue
            .last_received()
            .map(|entry| entry.kind)
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_ipc_received_payload() -> u32 {
    message::with(|queue| {
        queue
            .last_received()
            .map(|entry| entry.payload)
            .unwrap_or(INVALID_U32)
    })
}

#[no_mangle]
pub extern "C" fn unikern_ipc_depth() -> u32 {
    message::with(|queue| queue.depth() as u32)
}

#[no_mangle]
pub extern "C" fn unikern_ipc_sent() -> u32 {
    message::with(|queue| saturating_u32(queue.counters().0))
}

#[no_mangle]
pub extern "C" fn unikern_ipc_dropped() -> u32 {
    message::with(|queue| saturating_u32(queue.counters().1))
}

#[no_mangle]
pub extern "C" fn unikern_ipc_denied() -> u32 {
    message::with(|queue| saturating_u32(queue.counters().2))
}

#[no_mangle]
pub extern "C" fn unikern_ipc_received() -> u32 {
    message::with(|queue| saturating_u32(queue.counters().3))
}
