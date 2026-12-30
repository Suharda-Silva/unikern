use crate::module::{ActionKind, LifecycleError};
use crate::{allocator, capabilities, console, message, module, scheduler, ABI_VERSION, VERSION};

fn module_id(value: &str) -> Option<u32> {
    if let Ok(id) = value.parse::<u32>() {
        return Some(id);
    }
    module::with(|registry| registry.find(value))
}

fn print_modules() {
    console::write_str("  ID  STATE     CRASH  CAPS    STARTABLE  NAME\n");
    module::with(|registry| {
        for index in 0..registry.count() {
            if let Some(item) = registry.get(index) {
                console::write_fmt(format_args!(
                    "  {:<3} {:<9} {:<6} 0x{:04x}  {:<9}  {}\n",
                    item.id,
                    module::state_name(item.state),
                    item.crashes,
                    item.capabilities,
                    if item.startable { "yes" } else { "no" },
                    item.name
                ));
            }
        }
    });
}

fn print_logs() {
    module::with(|registry| {
        let total = registry.event_total();
        if total == 0 {
            console::write_str("no module events\n");
            return;
        }
        let retained = registry.retained_event_count();
        let oldest = registry.oldest_event_sequence();
        if oldest > 0 {
            console::write_fmt(format_args!(
                "event log truncated: oldest retained sequence is {}\n",
                oldest
            ));
        }
        let start = retained.saturating_sub(8);
        for index in start..retained {
            if let Some(event) = registry.event(index) {
                console::write_fmt(format_args!(
                    "  [{}] module {} event {}\n",
                    event.sequence, event.module_id, event.code
                ));
            }
        }
    });
}

fn lifecycle_message(action: &str, id: u32, result: Result<(), LifecycleError>) -> u32 {
    match result {
        Ok(()) => {
            console::write_fmt(format_args!("{} requested for module {}\n", action, id));
            0
        }
        Err(LifecycleError::UnknownModule) => {
            console::write_str("unknown module\n");
            1
        }
        Err(LifecycleError::UnsupportedModule) => {
            console::write_fmt(format_args!(
                "module {} is registered but not startable yet\n",
                id
            ));
            1
        }
        Err(LifecycleError::InvalidTransition) => {
            console::write_fmt(format_args!(
                "cannot {} module {} from its current state\n",
                action, id
            ));
            1
        }
        Err(LifecycleError::ActionQueueFull) => {
            console::write_str("host action queue is full; try again\n");
            1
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
            console::write_str("  caps             System capability mask\n");
            console::write_str("  ps               Scheduler task table\n");
            console::write_str("  modules          List isolated modules\n");
            console::write_str("  start <name|id>  Start a module worker\n");
            console::write_str("  stop <name|id>   Stop or cancel a module worker\n");
            console::write_str("  logs             Recent sequenced module events\n");
            console::write_str("  mq               IPC queue counters\n");
            console::write_str("  about            Project information\n");
            console::write_str("  clear            Clear terminal\n");
            console::write_str("  panic            Trigger a kernel panic\n");
            0
        }
        "version" => {
            console::write_fmt(format_args!("UniKern {}\nABI {}\n", VERSION, ABI_VERSION));
            0
        }
        "uptime" => {
            let seconds = crate::UPTIME_SECONDS.load(core::sync::atomic::Ordering::Relaxed);
            console::write_fmt(format_args!("uptime: {}s\n", seconds));
            0
        }
        "mem" => {
            console::write_fmt(format_args!(
                "heap: {} / {} bytes used\n",
                allocator::used(),
                allocator::capacity()
            ));
            0
        }
        "caps" => {
            console::write_fmt(format_args!(
                "system capability mask: 0x{:08x}\n",
                capabilities::system_mask()
            ));
            console::write_str("  log, clock, console, memory, ipc, module\n");
            console::write_str("  module masks are shown by the modules command\n");
            0
        }
        "ps" => {
            console::write_str("  PID  STATE     RUNTIME  NAME\n");
            for index in 0..scheduler::count() {
                if let Some(task) = scheduler::task(index) {
                    let state = match task.state {
                        scheduler::TaskState::Free => "free",
                        scheduler::TaskState::Ready => "ready",
                        scheduler::TaskState::Running => "running",
                    };
                    console::write_fmt(format_args!(
                        "  {:<4} {:<9} {:<8} {}\n",
                        task.id, state, task.runtime_seconds, task.name
                    ));
                }
            }
            0
        }
        "modules" => {
            print_modules();
            0
        }
        "logs" => {
            print_logs();
            0
        }
        "mq" => {
            let (sent, dropped, denied, received, depth) = message::with(|queue| {
                let (sent, dropped, denied, received) = queue.counters();
                (sent, dropped, denied, received, queue.depth())
            });
            console::write_fmt(format_args!(
                "messages sent: {}\nmessages received: {}\nmessages dropped: {}\nmessages denied: {}\nqueue depth: {}\n",
                sent, received, dropped, denied, depth
            ));
            0
        }
        "about" => {
            console::write_str("UniKern is the browser-hosted kernel for UnicornOS.\n");
            console::write_str("Minimal core, capability security, isolated modules.\n");
            console::write_str("License: MIT\n");
            0
        }
        "clear" => 0,
        "panic" => panic!("panic command requested by user"),
        _ => {
            if let Some(rest) = command.strip_prefix("start ") {
                match module_id(rest.trim()) {
                    Some(id) => {
                        let result = module::with(|registry| registry.request_start(id));
                        lifecycle_message("start", id, result)
                    }
                    None => {
                        console::write_str("unknown module\n");
                        1
                    }
                }
            } else if let Some(rest) = command.strip_prefix("stop ") {
                match module_id(rest.trim()) {
                    Some(id) => {
                        let result = module::with(|registry| registry.request_stop(id));
                        lifecycle_message("stop", id, result)
                    }
                    None => {
                        console::write_str("unknown module\n");
                        1
                    }
                }
            } else {
                console::write_fmt(format_args!("unknown command: {}\n", command));
                127
            }
        }
    }
}

pub fn action_code(kind: ActionKind) -> u32 {
    match kind {
        ActionKind::None => 0,
        ActionKind::Start => 1,
        ActionKind::Stop => 2,
    }
}
