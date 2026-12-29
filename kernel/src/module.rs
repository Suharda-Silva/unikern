use core::sync::atomic::{AtomicU32, Ordering};

const MAX_MODULES: usize = 8;
const MAX_EVENTS: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModuleState {
    Empty,
    Stopped,
    Running,
    Crashed,
    Suspended,
}

#[derive(Clone, Copy)]
pub struct Module {
    pub id: u32,
    pub name: &'static str,
    pub state: ModuleState,
    pub capabilities: u32,
    pub crashes: u32,
}

#[derive(Clone, Copy)]
pub struct Event {
    pub module_id: u32,
    pub code: u32,
}

pub const ACTION_NONE: u32 = 0;
pub const ACTION_START: u32 = 1;
pub const ACTION_STOP: u32 = 2;

static MODULE_COUNT: AtomicU32 = AtomicU32::new(0);
static EVENT_COUNT: AtomicU32 = AtomicU32::new(0);
static ACTION: AtomicU32 = AtomicU32::new(ACTION_NONE);
static ACTION_MODULE: AtomicU32 = AtomicU32::new(0);

static mut MODULES: [Module; MAX_MODULES] = [Module {
    id: 0,
    name: "",
    state: ModuleState::Empty,
    capabilities: 0,
    crashes: 0,
}; MAX_MODULES];

static mut EVENTS: [Event; MAX_EVENTS] = [Event { module_id: 0, code: 0 }; MAX_EVENTS];

pub fn init() {
    unsafe {
        MODULES[0] = Module {
            id: 1,
            name: "clock",
            state: ModuleState::Stopped,
            capabilities: 0b100001,
            crashes: 0,
        };
        MODULES[1] = Module {
            id: 2,
            name: "vfs",
            state: ModuleState::Stopped,
            capabilities: 0b100000,
            crashes: 0,
        };
    }
    MODULE_COUNT.store(2, Ordering::SeqCst);
}

pub fn count() -> usize {
    MODULE_COUNT.load(Ordering::Relaxed) as usize
}

pub fn get(index: usize) -> Option<Module> {
    if index >= count() {
        return None;
    }
    unsafe { Some(MODULES[index]) }
}

fn find_index(id: u32) -> Option<usize> {
    for index in 0..count() {
        unsafe {
            if MODULES[index].id == id {
                return Some(index);
            }
        }
    }
    None
}

pub fn find(name: &str) -> Option<u32> {
    for index in 0..count() {
        unsafe {
            if MODULES[index].name == name {
                return Some(MODULES[index].id);
            }
        }
    }
    None
}

pub fn request_start(id: u32) -> bool {
    let Some(index) = find_index(id) else { return false; };
    unsafe {
        if MODULES[index].state == ModuleState::Running {
            return false;
        }
        MODULES[index].state = ModuleState::Suspended;
    }
    record(id, state_code(ModuleState::Suspended));
    ACTION_MODULE.store(id, Ordering::SeqCst);
    ACTION.store(ACTION_START, Ordering::SeqCst);
    true
}

pub fn request_stop(id: u32) -> bool {
    let Some(index) = find_index(id) else { return false; };
    unsafe {
        if MODULES[index].state != ModuleState::Running {
            return false;
        }
    }
    ACTION_MODULE.store(id, Ordering::SeqCst);
    ACTION.store(ACTION_STOP, Ordering::SeqCst);
    true
}

pub fn pending_action() -> u32 {
    ACTION.load(Ordering::SeqCst)
}

pub fn pending_module() -> u32 {
    ACTION_MODULE.load(Ordering::SeqCst)
}

pub fn clear_action() {
    ACTION.store(ACTION_NONE, Ordering::SeqCst);
}

pub fn state_code(state: ModuleState) -> u32 {
    match state {
        ModuleState::Empty | ModuleState::Stopped => 0,
        ModuleState::Running => 1,
        ModuleState::Crashed => 2,
        ModuleState::Suspended => 3,
    }
}

pub fn set_state(id: u32, state: ModuleState) -> bool {
    let Some(index) = find_index(id) else { return false; };
    unsafe {
        if state == ModuleState::Crashed {
            MODULES[index].crashes += 1;
        }
        MODULES[index].state = state;
    }
    record(id, state_code(state));
    true
}

pub fn record(module_id: u32, code: u32) {
    let sequence = EVENT_COUNT.fetch_add(1, Ordering::Relaxed) as usize;
    unsafe {
        EVENTS[sequence % MAX_EVENTS] = Event { module_id, code };
    }
}

pub fn events() -> usize {
    EVENT_COUNT.load(Ordering::Relaxed) as usize
}

pub fn event(index: usize) -> Option<Event> {
    if index >= events() {
        return None;
    }
    unsafe { Some(EVENTS[index % MAX_EVENTS]) }
}

pub fn state_name(state: ModuleState) -> &'static str {
    match state {
        ModuleState::Empty => "empty",
        ModuleState::Stopped => "stopped",
        ModuleState::Running => "running",
        ModuleState::Crashed => "crashed",
        ModuleState::Suspended => "starting",
    }
}
