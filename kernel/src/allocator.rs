use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::{AtomicUsize, Ordering};

const HEAP_SIZE: usize = 64 * 1024;

pub struct BumpAlloc;

static mut HEAP: [u8; HEAP_SIZE] = [0; HEAP_SIZE];
static NEXT: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for BumpAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let base = HEAP.as_ptr() as usize;
        let mut offset = NEXT.load(Ordering::Relaxed);

        loop {
            let aligned = (base + offset + layout.align() - 1) & !(layout.align() - 1);
            let start = aligned - base;
            let end = start.saturating_add(layout.size());
            if end > HEAP_SIZE { return core::ptr::null_mut(); }
            match NEXT.compare_exchange_weak(offset, end, Ordering::SeqCst, Ordering::Relaxed) {
                Ok(_) => return HEAP.as_mut_ptr().add(start),
                Err(current) => offset = current,
            }
        }
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
}

pub fn used() -> usize { NEXT.load(Ordering::Relaxed) }
pub fn capacity() -> usize { HEAP_SIZE }
