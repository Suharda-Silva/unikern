use core::sync::atomic::{AtomicU32, Ordering};

const MAX_TASKS: usize = 8;

#[derive(Clone, Copy)]
pub enum TaskState { Free, Ready, Running, Sleeping }

#[derive(Clone, Copy)]
pub struct Task { pub id: u32, pub name: &'static str, pub state: TaskState, pub runtime_seconds: u64 }

static TASK_COUNT: AtomicU32 = AtomicU32::new(0);
static mut TASKS: [Task; MAX_TASKS] = [Task { id: 0, name: "", state: TaskState::Free, runtime_seconds: 0 }; MAX_TASKS];

pub fn init() {
    unsafe {
        TASKS[0] = Task { id: 1, name: "kernel", state: TaskState::Running, runtime_seconds: 0 };
        TASKS[1] = Task { id: 2, name: "idle", state: TaskState::Ready, runtime_seconds: 0 };
    }
    TASK_COUNT.store(2, Ordering::SeqCst);
}

pub fn tick(seconds: u64) { unsafe { TASKS[0].runtime_seconds = seconds; } }
pub fn count() -> usize { TASK_COUNT.load(Ordering::Relaxed) as usize }

pub fn task(index: usize) -> Option<Task> {
    if index >= count() { return None; }
    unsafe { Some(TASKS[index]) }
}
