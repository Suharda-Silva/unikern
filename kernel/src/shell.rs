use crate::{allocator, capabilities, console, message, scheduler, ABI_VERSION, VERSION};

pub fn execute(input: &str) -> u32 {
    let command = input.trim();
    match command {
        "" => 0,
        "help" => {
            console::write_str("Commands:\n");
            console::write_str("  help      Show this help\n");
            console::write_str("  version   Kernel and ABI version\n");
            console::write_str("  uptime    Seconds since boot\n");
            console::write_str("  mem       Heap usage\n");
            console::write_str("  caps      Capability mask\n");
            console::write_str("  ps        Scheduler tasks\n");
            console::write_str("  mq        Message queue counters\n");
            console::write_str("  about     Project information\n");
            console::write_str("  clear     Clear terminal\n");
            console::write_str("  panic     Trigger a kernel panic\n");
            0
        }
        "version" => { console::write_fmt(format_args!("UniKern {}\nABI {}\n", VERSION, ABI_VERSION)); 0 }
        "uptime" => {
            let seconds = crate::UPTIME_SECONDS.load(core::sync::atomic::Ordering::Relaxed);
            console::write_fmt(format_args!("uptime: {}s\n", seconds)); 0
        }
        "mem" => {
            console::write_fmt(format_args!("heap: {} / {} bytes used\n", allocator::used(), allocator::capacity())); 0
        }
        "caps" => {
            console::write_fmt(format_args!("capability mask: 0x{:08x}\n", capabilities::mask()));
            console::write_str("  log, clock, console, memory\n"); 0
        }
        "ps" => {
            console::write_str("  PID  STATE     RUNTIME  NAME\n");
            for index in 0..scheduler::count() {
                if let Some(task) = scheduler::task(index) {
                    let state = match task.state {
                        scheduler::TaskState::Free => "free",
                        scheduler::TaskState::Ready => "ready",
                        scheduler::TaskState::Running => "running",
                        scheduler::TaskState::Sleeping => "sleeping",
                    };
                    console::write_fmt(format_args!("  {:<4} {:<9} {:<8} {}\n", task.id, state, task.runtime_seconds, task.name));
                }
            }
            0
        }
        "mq" => {
            let (sent, dropped) = message::counters();
            console::write_fmt(format_args!("messages sent: {}\nmessages dropped: {}\n", sent, dropped)); 0
        }
        "about" => {
            console::write_str("UniKern is the browser-hosted kernel for UnicornOS.\n");
            console::write_str("Minimal core, capability security, isolated modules.\n");
            console::write_str("License: MIT\n"); 0
        }
        "clear" => 0,
        "panic" => panic!("panic command requested by user"),
        _ => { console::write_fmt(format_args!("unknown command: {}\n", command)); 127 }
    }
}
