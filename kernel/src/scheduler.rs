use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU32, Ordering};

const MAX_TASKS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TaskState {
    Free,
    Ready,
    Running,
}

#[derive(Clone, Copy, Debug)]
pub struct Task {
    pub id: u32,
    pub name: &'static str,
    pub state: TaskState,
    pub runtime_seconds: u64,
}

impl Task {
    const EMPTY: Self = Self {
        id: 0,
        name: "",
        state: TaskState::Free,
        runtime_seconds: 0,
    };
}

struct Tasks(UnsafeCell<[Task; MAX_TASKS]>);

// Safety: the browser host serialises ABI calls. This is a display table for
// the browser profile, not a native scheduler.
unsafe impl Sync for Tasks {}

static TASKS: Tasks = Tasks(UnsafeCell::new([Task::EMPTY; MAX_TASKS]));
static TASK_COUNT: AtomicU32 = AtomicU32::new(0);

pub fn init() {
    // Safety: serialised host calls, as described on Tasks.
    unsafe {
        let tasks = &mut *TASKS.0.get();
        *tasks = [Task::EMPTY; MAX_TASKS];
        tasks[0] = Task {
            id: 1,
            name: "kernel",
            state: TaskState::Running,
            runtime_seconds: 0,
        };
        tasks[1] = Task {
            id: 2,
            name: "idle",
            state: TaskState::Ready,
            runtime_seconds: 0,
        };
    }
    TASK_COUNT.store(2, Ordering::SeqCst);
}

pub fn tick(seconds: u64) {
    if count() == 0 {
        return;
    }
    // Safety: serialised host calls, as described on Tasks.
    unsafe {
        (*TASKS.0.get())[0].runtime_seconds = seconds;
    }
}

pub fn count() -> usize {
    TASK_COUNT.load(Ordering::Relaxed) as usize
}

pub fn task(index: usize) -> Option<Task> {
    if index >= count() {
        None
    } else {
        // Safety: serialised host calls, as described on Tasks.
        Some(unsafe { (*TASKS.0.get())[index] })
    }
}
