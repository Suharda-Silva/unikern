use crate::{allocator, capabilities, console, message, module, scheduler, ABI_VERSION, VERSION};

fn module_id(value: &str) -> Option<u32> {
    if let Ok(id) = value.parse::<u32>() {
        return Some(id);
    }
    module::find(value)
}

fn print_modules() {
    console::write_str("  ID  STATE     CRASH  CAPS    NAME\n");
    for index in 0..module::count() {
        if let Some(item) = module::get(index) {
            console::write_fmt(format_args!(
                "  {:<3} {:<9} {:<6} 0x{:04x}  {}\n",
                item.id,
                module::state_name(item.state),
                item.crashes,
                item.capabilities,
                item.name
            ));
        }
    }
}

fn print_logs() {
    let total = module::events();
    if total == 0 {
        console::write_str("no module events\n");
        return;
    }
    let start = total.saturating_sub(8);
    for index in start..total {
        if let Some(event) = module::event(index) {
            console::write_fmt(format_args!("  [{}] module {} event {}\n", index, event.module_id, event.code));
        }
    }
}

pub fn execute(input: &str) -> u32 {
    let command = input.trim();
    match command {
        "" => 0,
        "help" => {
            console::write_str("Commands:\n");
            console::write_str("  help             Show this help\n");
            console::write_str("  version          Kernel and ABI version\n");
            console::write_str("  uptime           Seconds since boot\n");
            console::write_str("  mem              Heap usage\n");
            console::write_str("  caps             Capability mask\n");
            console::write_str("  ps               Scheduler tasks\n");
            console::write_str("  modules          List isolated modules\n");
            console::write_str("  start <name|id>  Start a module worker\n");
            console::write_str("  stop <name|id>   Stop a module worker\n");
            console::write_str("  logs             Recent module events\n");
            console::write_str("  mq               IPC queue counters\n");
            console::write_str("  about            Project information\n");
            console::write_str("  clear            Clear terminal\n");
            console::write_str("  panic            Trigger a kernel panic\n");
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
            console::write_str("  log, clock, console, memory, ipc, module\n"); 0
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
        "modules" => { print_modules(); 0 }
        "logs" => { print_logs(); 0 }
        "mq" => {
            let (sent, dropped, denied) = message::counters();
            console::write_fmt(format_args!("messages sent: {}\nmessages dropped: {}\nmessages denied: {}\n", sent, dropped, denied)); 0
        }
        "about" => {
            console::write_str("UniKern is the browser-hosted kernel for UnicornOS.\n");
            console::write_str("Minimal core, capability security, isolated modules.\n");
            console::write_str("License: MIT\n"); 0
        }
        "clear" => 0,
        "panic" => panic!("panic command requested by user"),
        _ => {
            if let Some(rest) = command.strip_prefix("start ") {
                if let Some(id) = module_id(rest) {
                    if module::request_start(id) {
                        console::write_fmt(format_args!("start requested for module {}\n", id));
                        0
                    } else {
                        console::write_str("module is already running or unknown\n"); 1
                    }
                } else {
                    console::write_str("unknown module\n"); 1
                }
            } else if let Some(rest) = command.strip_prefix("stop ") {
                if let Some(id) = module_id(rest) {
                    if module::request_stop(id) {
                        console::write_fmt(format_args!("stop requested for module {}\n", id));
                        0
                    } else {
                        console::write_str("module is not running or unknown\n"); 1
                    }
                } else {
                    console::write_str("unknown module\n"); 1
                }
            } else {
                console::write_fmt(format_args!("unknown command: {}\n", command));
                127
            }
        }
    }
}
