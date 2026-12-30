#[cfg(target_arch = "wasm32")]
use core::alloc::{GlobalAlloc, Layout};
#[cfg(target_arch = "wasm32")]
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering};

const HEAP_SIZE: usize = 64 * 1024;
#[cfg(target_arch = "wasm32")]
const MAX_ALIGNMENT: usize = 16;

#[cfg(target_arch = "wasm32")]
#[repr(align(16))]
#[cfg(target_arch = "wasm32")]
struct Heap([u8; HEAP_SIZE]);

#[cfg(target_arch = "wasm32")]
struct HeapCell(UnsafeCell<Heap>);

#[cfg(target_arch = "wasm32")]
// Safety: allocation offsets are reserved with an atomic compare-exchange.
// Returned regions are never reused because this is a bump allocator.
#[cfg(target_arch = "wasm32")]
unsafe impl Sync for HeapCell {}

#[cfg(target_arch = "wasm32")]
static HEAP: HeapCell = HeapCell(UnsafeCell::new(Heap([0; HEAP_SIZE])));
static NEXT: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_arch = "wasm32")]
pub struct BumpAlloc;

// Safety: alloc returns either null or a unique, suitably aligned region of
// at least layout.size() bytes inside the static heap. Regions are never
// freed or reused, so dealloc is intentionally a no-op. Alignments above
// MAX_ALIGNMENT are rejected with null rather than returned misaligned.
#[cfg(target_arch = "wasm32")]
unsafe impl GlobalAlloc for BumpAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > MAX_ALIGNMENT {
            return core::ptr::null_mut();
        }
        if layout.size() == 0 {
            // Safety: heap base is 16-byte aligned and layout alignment has
            // already been bounded above.
            return unsafe { (*HEAP.0.get()).0.as_mut_ptr() };
        }

        let mut offset = NEXT.load(Ordering::Relaxed);
        loop {
            let Some(padded) = offset.checked_add(layout.align() - 1) else {
                return core::ptr::null_mut();
            };
            let start = padded & !(layout.align() - 1);
            let Some(end) = start.checked_add(layout.size()) else {
                return core::ptr::null_mut();
            };
            if end > HEAP_SIZE {
                return core::ptr::null_mut();
            }
            match NEXT.compare_exchange_weak(offset, end, Ordering::SeqCst, Ordering::Relaxed) {
                // Safety: start..end was atomically reserved inside the heap.
                Ok(_) => return unsafe { (*HEAP.0.get()).0.as_mut_ptr().add(start) },
                Err(current) => offset = current,
            }
        }
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
}

pub fn used() -> usize {
    NEXT.load(Ordering::Relaxed)
}

pub const fn capacity() -> usize {
    HEAP_SIZE
}
