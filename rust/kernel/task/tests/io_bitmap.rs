// SPDX-License-Identifier: GPL-2.0-only
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Mutex;

use task::io_bitmap::{self, IoBitmap};
use task::CredentialError;

static TEST_LOCK: Mutex<()> = Mutex::new(());

thread_local! {
    static FAIL_ALLOCATION: Cell<bool> = const { Cell::new(false) };
}

struct FailAllocation;

#[global_allocator]
static ALLOCATOR: FailAllocation = FailAllocation;

unsafe impl GlobalAlloc for FailAllocation {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if FAIL_ALLOCATION.with(|fail| fail.get()) {
            core::ptr::null_mut()
        } else {
            // SAFETY: the system allocator receives the original layout.
            unsafe { System.alloc(layout) }
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the pointer and layout came from the system allocator.
        unsafe { System.dealloc(ptr, layout) }
    }
}

struct FailNextAllocation;

impl FailNextAllocation {
    fn arm() -> Self {
        FAIL_ALLOCATION.with(|fail| fail.set(true));
        Self
    }
}

impl Drop for FailNextAllocation {
    fn drop(&mut self) {
        FAIL_ALLOCATION.with(|fail| fail.set(false));
    }
}

#[test]
fn range_validation_covers_overflow_zero_and_boundaries() {
    assert_eq!(
        io_bitmap::validate_range(0, 0),
        Err(CredentialError::InvalidId)
    );
    assert_eq!(
        io_bitmap::validate_range(65_536, 1),
        Err(CredentialError::InvalidId)
    );
    assert_eq!(io_bitmap::validate_range(65_535, 1), Ok(()));
    assert_eq!(
        io_bitmap::validate_range(u64::MAX, 1),
        Err(CredentialError::InvalidId)
    );
    assert_eq!(
        io_bitmap::validate_range(1, u64::MAX),
        Err(CredentialError::InvalidId)
    );
}

#[test]
fn bitmap_allocation_failure_is_atomic_and_retry_succeeds() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let result = {
        let _failure = FailNextAllocation::arm();
        IoBitmap::new()
    };
    assert!(matches!(result, Err(CredentialError::OutOfMemory)));

    let bitmap = IoBitmap::new().unwrap();
    assert!(bitmap.words().iter().all(|&word| word == u64::MAX));
    assert_eq!(bitmap.max, 0);
    assert_eq!(bitmap.refcount, 1);
}

#[test]
fn bitmap_ranges_update_bits_max_and_sequence() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut bitmap = IoBitmap::new().unwrap();
    bitmap.set_range(0, 1, true).unwrap();
    assert_eq!(bitmap.words()[0] & 1, 0);
    assert!(!bitmap.update_max());
    assert_eq!(bitmap.max, 8);
    let first = io_bitmap::next_sequence();
    bitmap.sequence = first;
    bitmap.set_range(0, 1, false).unwrap();
    assert_eq!(bitmap.words()[0] & 1, 1);
    assert!(bitmap.update_max());
    let second = io_bitmap::next_sequence();
    assert!(second > first);

    bitmap.set_range(65_535, 1, true).unwrap();
    assert_eq!(bitmap.words()[1023] & (1u64 << 63), 0);
    assert!(!bitmap.update_max());
    assert_eq!(bitmap.max, 8192);
}

#[test]
fn task_bitmap_ownership_is_lazy_and_reboot_resets_it() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    task::boot_task_pool(1);
    task::create_init_task().unwrap();
    assert!(task::current().io_bitmap().is_none());
    task::current_task_mut()
        .unwrap()
        .set_io_bitmap(IoBitmap::new().unwrap());
    assert!(task::current().io_bitmap().is_some());
    assert!(task::current_task_mut().unwrap().take_io_bitmap().is_some());
    assert!(task::current().io_bitmap().is_none());

    task::current_task_mut()
        .unwrap()
        .set_io_bitmap(IoBitmap::new().unwrap());
    task::boot_task_pool(1);
    assert!(task::task_mut(0).io_bitmap().is_none());
}

#[test]
fn task_bitmap_ends_at_the_last_port() {
    let bitmap = IoBitmap::new().unwrap();
    assert_eq!(core::mem::size_of_val(bitmap.words()), 8192);
    assert_eq!(core::mem::size_of::<IoBitmap>(), 8208);
    assert_eq!(
        bitmap.words().as_ptr() as usize - std::ptr::addr_of!(bitmap.sequence) as usize,
        16
    );
}
