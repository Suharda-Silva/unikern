use crate::capabilities::{CAP_CLOCK, CAP_IPC, CAP_LOG};
use core::cell::UnsafeCell;

pub const MAX_MODULES: usize = 8;
pub const MAX_EVENTS: usize = 32;
pub const MAX_PENDING_ACTIONS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModuleState {
    Empty,
    Stopped,
    Starting,
    Running,
    Stopping,
    Crashed,
    Suspended,
}

#[derive(Clone, Copy, Debug)]
pub struct Module {
    pub id: u32,
    pub name: &'static str,
    pub state: ModuleState,
    pub capabilities: u32,
    pub crashes: u32,
    pub startable: bool,
}

impl Module {
    const EMPTY: Self = Self {
        id: 0,
        name: "",
        state: ModuleState::Empty,
        capabilities: 0,
        crashes: 0,
        startable: false,
    };
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub sequence: u64,
    pub module_id: u32,
    pub code: u32,
}

impl Event {
    const EMPTY: Self = Self {
        sequence: 0,
        module_id: 0,
        code: 0,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActionKind {
    None,
    Start,
    Stop,
}

#[derive(Clone, Copy, Debug)]
pub struct Action {
    pub kind: ActionKind,
    pub module_id: u32,
}

impl Action {
    const NONE: Self = Self {
        kind: ActionKind::None,
        module_id: 0,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LifecycleError {
    UnknownModule,
    UnsupportedModule,
    InvalidTransition,
    ActionQueueFull,
}

impl LifecycleError {
    pub const fn code(self) -> u32 {
        match self {
            Self::UnknownModule => 2,
            Self::UnsupportedModule => 3,
            Self::InvalidTransition => 4,
            Self::ActionQueueFull => 5,
        }
    }
}

/// Host-independent module registry, lifecycle state machine, bounded host
/// action queue and sequenced event ring.
///
/// The browser adapter owns one global instance. Tests and future native or
/// simulator adapters can own local instances without touching global state.
#[derive(Clone, Copy, Debug)]
pub struct Registry {
    modules: [Module; MAX_MODULES],
    count: usize,
    events: [Event; MAX_EVENTS],
    event_total: u64,
    actions: [Action; MAX_PENDING_ACTIONS],
    action_head: usize,
    action_len: usize,
}

impl Registry {
    pub const fn new() -> Self {
        Self {
            modules: [Module::EMPTY; MAX_MODULES],
            count: 0,
            events: [Event::EMPTY; MAX_EVENTS],
            event_total: 0,
            actions: [Action::NONE; MAX_PENDING_ACTIONS],
            action_head: 0,
            action_len: 0,
        }
    }

    pub fn init(&mut self) {
        *self = Self::new();
        self.modules[0] = Module {
            id: 1,
            name: "clock",
            state: ModuleState::Stopped,
            // Matches web/modules/clock.manifest.json: log, clock and ipc.
            // Deliberately no module-control capability.
            capabilities: CAP_LOG | CAP_CLOCK | CAP_IPC,
            crashes: 0,
            startable: true,
        };
        self.modules[1] = Module {
            id: 2,
            name: "vfs",
            state: ModuleState::Stopped,
            // Reserved registry entry only. No worker or manifest exists yet,
            // so it receives no capabilities and cannot be started.
            capabilities: 0,
            crashes: 0,
            startable: false,
        };
        self.count = 2;
    }

    pub const fn count(&self) -> usize {
        self.count
    }

    pub fn get(&self, index: usize) -> Option<Module> {
        if index >= self.count {
            None
        } else {
            Some(self.modules[index])
        }
    }

    fn find_index(&self, id: u32) -> Option<usize> {
        self.modules[..self.count]
            .iter()
            .position(|module| module.id == id)
    }

    pub fn find(&self, name: &str) -> Option<u32> {
        self.modules[..self.count]
            .iter()
            .find(|module| module.name == name)
            .map(|module| module.id)
    }

    fn enqueue(&mut self, action: Action) -> Result<(), LifecycleError> {
        if self.action_len >= MAX_PENDING_ACTIONS {
            return Err(LifecycleError::ActionQueueFull);
        }
        let tail = (self.action_head + self.action_len) % MAX_PENDING_ACTIONS;
        self.actions[tail] = action;
        self.action_len += 1;
        Ok(())
    }

    pub fn request_start(&mut self, id: u32) -> Result<(), LifecycleError> {
        let index = self.find_index(id).ok_or(LifecycleError::UnknownModule)?;
        let module = self.modules[index];
        if !module.startable {
            return Err(LifecycleError::UnsupportedModule);
        }
        if !matches!(module.state, ModuleState::Stopped | ModuleState::Crashed) {
            return Err(LifecycleError::InvalidTransition);
        }
        if self.action_len >= MAX_PENDING_ACTIONS {
            return Err(LifecycleError::ActionQueueFull);
        }
        self.modules[index].state = ModuleState::Starting;
        self.record(id, state_code(ModuleState::Starting));
        self.enqueue(Action {
            kind: ActionKind::Start,
            module_id: id,
        })
    }

    pub fn request_stop(&mut self, id: u32) -> Result<(), LifecycleError> {
        let index = self.find_index(id).ok_or(LifecycleError::UnknownModule)?;
        let module = self.modules[index];
        if !matches!(module.state, ModuleState::Starting | ModuleState::Running) {
            return Err(LifecycleError::InvalidTransition);
        }
        if self.action_len >= MAX_PENDING_ACTIONS {
            return Err(LifecycleError::ActionQueueFull);
        }
        self.modules[index].state = ModuleState::Stopping;
        self.record(id, state_code(ModuleState::Stopping));
        self.enqueue(Action {
            kind: ActionKind::Stop,
            module_id: id,
        })
    }

    pub fn pending_action(&self) -> Action {
        if self.action_len == 0 {
            Action::NONE
        } else {
            self.actions[self.action_head]
        }
    }

    pub fn clear_action(&mut self) {
        if self.action_len == 0 {
            return;
        }
        self.actions[self.action_head] = Action::NONE;
        self.action_head = (self.action_head + 1) % MAX_PENDING_ACTIONS;
        self.action_len -= 1;
    }

    pub const fn pending_action_count(&self) -> usize {
        self.action_len
    }

    /// Apply a host-reported state transition.
    ///
    /// Duplicate reports are idempotent. Invalid transitions change nothing.
    /// The crash counter increments only when a module enters `Crashed`.
    pub fn set_state(&mut self, id: u32, state: ModuleState) -> Result<(), LifecycleError> {
        let index = self.find_index(id).ok_or(LifecycleError::UnknownModule)?;
        let current = self.modules[index].state;
        if current == state {
            return Ok(());
        }
        let valid = matches!(
            (current, state),
            (ModuleState::Starting, ModuleState::Running)
                | (ModuleState::Starting, ModuleState::Stopped)
                | (ModuleState::Starting, ModuleState::Crashed)
                | (ModuleState::Running, ModuleState::Stopped)
                | (ModuleState::Running, ModuleState::Crashed)
                | (ModuleState::Stopping, ModuleState::Stopped)
                | (ModuleState::Stopping, ModuleState::Crashed)
                | (ModuleState::Crashed, ModuleState::Stopped)
                | (ModuleState::Suspended, ModuleState::Stopped)
        );
        if !valid {
            return Err(LifecycleError::InvalidTransition);
        }
        if state == ModuleState::Crashed {
            self.modules[index].crashes = self.modules[index].crashes.saturating_add(1);
        }
        self.modules[index].state = state;
        self.record(id, state_code(state));
        Ok(())
    }

    fn record(&mut self, module_id: u32, code: u32) {
        let sequence = self.event_total;
        self.events[(sequence as usize) % MAX_EVENTS] = Event {
            sequence,
            module_id,
            code,
        };
        self.event_total = self.event_total.saturating_add(1);
    }

    pub const fn event_total(&self) -> u64 {
        self.event_total
    }

    pub const fn retained_event_count(&self) -> usize {
        if self.event_total < MAX_EVENTS as u64 {
            self.event_total as usize
        } else {
            MAX_EVENTS
        }
    }

    pub const fn oldest_event_sequence(&self) -> u64 {
        self.event_total
            .saturating_sub(self.retained_event_count() as u64)
    }

    /// Return a retained event by position, oldest first.
    pub fn event(&self, index: usize) -> Option<Event> {
        if index >= self.retained_event_count() {
            return None;
        }
        let sequence = self.oldest_event_sequence() + index as u64;
        let event = self.events[(sequence as usize) % MAX_EVENTS];
        if event.sequence == sequence {
            Some(event)
        } else {
            None
        }
    }
}

pub const fn state_code(state: ModuleState) -> u32 {
    match state {
        ModuleState::Empty => u32::MAX,
        ModuleState::Stopped => 0,
        ModuleState::Running => 1,
        ModuleState::Crashed => 2,
        ModuleState::Starting => 3,
        ModuleState::Stopping => 4,
        ModuleState::Suspended => 5,
    }
}

pub const fn state_from_code(code: u32) -> Option<ModuleState> {
    match code {
        0 => Some(ModuleState::Stopped),
        1 => Some(ModuleState::Running),
        2 => Some(ModuleState::Crashed),
        3 => Some(ModuleState::Starting),
        4 => Some(ModuleState::Stopping),
        5 => Some(ModuleState::Suspended),
        _ => None,
    }
}

pub const fn state_name(state: ModuleState) -> &'static str {
    match state {
        ModuleState::Empty => "empty",
        ModuleState::Stopped => "stopped",
        ModuleState::Starting => "starting",
        ModuleState::Running => "running",
        ModuleState::Stopping => "stopping",
        ModuleState::Crashed => "crashed",
        ModuleState::Suspended => "suspended",
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

struct GlobalRegistry(UnsafeCell<Registry>);

// Safety: the browser host serialises every ABI call on one JavaScript
// thread. Native and simulator adapters must provide their own locking or
// own a local Registry instead of using this global.
unsafe impl Sync for GlobalRegistry {}

static REGISTRY: GlobalRegistry = GlobalRegistry(UnsafeCell::new(Registry::new()));

pub fn with<R>(operation: impl FnOnce(&mut Registry) -> R) -> R {
    // Safety: see the Sync justification above. The reference does not escape.
    operation(unsafe { &mut *REGISTRY.0.get() })
}

pub fn init() {
    with(|registry| registry.init());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capabilities::CAP_MODULE;

    fn registry() -> Registry {
        let mut registry = Registry::new();
        registry.init();
        registry
    }

    #[test]
    fn clock_has_least_privilege_and_no_module_control() {
        let registry = registry();
        let clock = registry.get(0).unwrap();
        assert_eq!(clock.capabilities, CAP_LOG | CAP_CLOCK | CAP_IPC);
        assert_eq!(clock.capabilities & CAP_MODULE, 0);
        let vfs = registry.get(1).unwrap();
        assert_eq!(vfs.capabilities, 0);
        assert!(!vfs.startable);
    }

    #[test]
    fn unsupported_module_cannot_start_or_crash() {
        let mut registry = registry();
        assert_eq!(
            registry.request_start(2),
            Err(LifecycleError::UnsupportedModule)
        );
        assert_eq!(registry.get(1).unwrap().state, ModuleState::Stopped);
        assert_eq!(registry.get(1).unwrap().crashes, 0);
        assert_eq!(registry.pending_action_count(), 0);
    }

    #[test]
    fn pending_actions_are_queued_not_overwritten() {
        let mut registry = registry();
        registry.request_start(1).unwrap();
        registry.set_state(1, ModuleState::Running).unwrap();
        registry.request_stop(1).unwrap();
        assert_eq!(registry.pending_action_count(), 2);
        assert_eq!(registry.pending_action().kind, ActionKind::Start);
        registry.clear_action();
        assert_eq!(registry.pending_action().kind, ActionKind::Stop);
        registry.clear_action();
        assert_eq!(registry.pending_action().kind, ActionKind::None);
    }

    #[test]
    fn starting_module_can_be_cancelled() {
        let mut registry = registry();
        registry.request_start(1).unwrap();
        registry.request_stop(1).unwrap();
        assert_eq!(registry.get(0).unwrap().state, ModuleState::Stopping);
        registry.set_state(1, ModuleState::Stopped).unwrap();
        assert_eq!(registry.get(0).unwrap().state, ModuleState::Stopped);
    }

    #[test]
    fn duplicate_crash_report_does_not_inflate_counter() {
        let mut registry = registry();
        registry.request_start(1).unwrap();
        registry.set_state(1, ModuleState::Crashed).unwrap();
        registry.set_state(1, ModuleState::Crashed).unwrap();
        assert_eq!(registry.get(0).unwrap().crashes, 1);
    }

    #[test]
    fn invalid_transition_changes_nothing() {
        let mut registry = registry();
        assert_eq!(
            registry.set_state(1, ModuleState::Running),
            Err(LifecycleError::InvalidTransition)
        );
        assert_eq!(registry.get(0).unwrap().state, ModuleState::Stopped);
        assert_eq!(registry.event_total(), 0);
    }

    #[test]
    fn event_ring_reports_sequence_and_truncation() {
        let mut registry = registry();
        for _ in 0..20 {
            registry.request_start(1).unwrap();
            registry.set_state(1, ModuleState::Stopped).unwrap();
            registry.clear_action();
        }
        assert_eq!(registry.event_total(), 40);
        assert_eq!(registry.retained_event_count(), MAX_EVENTS);
        assert_eq!(registry.oldest_event_sequence(), 8);
        assert_eq!(registry.event(0).unwrap().sequence, 8);
        assert_eq!(registry.event(31).unwrap().sequence, 39);
        assert!(registry.event(32).is_none());
    }

    #[test]
    fn deterministic_property_lifecycle_invariants_hold() {
        let mut registry = registry();
        let mut seed = 0x554e_494b_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for _ in 0..10_000 {
            let id = 1 + next() % 3;
            match next() % 5 {
                0 => {
                    let _ = registry.request_start(id);
                }
                1 => {
                    let _ = registry.request_stop(id);
                }
                2 => {
                    let state = state_from_code(next() % 7).unwrap_or(ModuleState::Stopped);
                    let _ = registry.set_state(id, state);
                }
                3 => registry.clear_action(),
                _ => {}
            }
            assert!(registry.pending_action_count() <= MAX_PENDING_ACTIONS);
            assert!(registry.retained_event_count() <= MAX_EVENTS);
            for index in 0..registry.count() {
                let module = registry.get(index).unwrap();
                assert_eq!(module.capabilities & CAP_MODULE, 0);
                if !module.startable {
                    assert_eq!(module.state, ModuleState::Stopped);
                    assert_eq!(module.crashes, 0);
                }
            }
            if registry.retained_event_count() > 0 {
                let first = registry.event(0).unwrap();
                assert_eq!(first.sequence, registry.oldest_event_sequence());
            }
        }
    }
}
