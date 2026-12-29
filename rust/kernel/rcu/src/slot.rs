// SPDX-License-Identifier: GPL-2.0-only
//! Exclusive borrowing of address-stable kernel model storage.
use core::cell::UnsafeCell;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, Ordering};

pub struct Slot<T> {
    busy: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: construction requires Send or the private transfer invariant
// below. Only the winner of the acquire CAS creates a reference. Forgetting
// the guard leaves the slot unavailable. A panic releases it via Drop.
unsafe impl<T> Sync for Slot<T> {}

impl<T: Send> Slot<T> {
    pub const fn new(value: T) -> Self {
        Self {
            busy: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }
}

impl<T> Slot<T> {
    /// # Safety
    /// Access to the value on successive threads must be sound under
    /// exclusive access, including any raw links it holds.
    pub(crate) const unsafe fn linked(value: T) -> Self {
        Self {
            busy: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    pub fn as_ptr(&self) -> *mut T {
        self.value.get()
    }

    pub fn try_borrow(&'static self) -> Option<Guard<T>> {
        self.busy
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()?;
        // SAFETY: unique until Guard::drop. The slot is static.
        Some(Guard {
            busy: &self.busy,
            value: unsafe { &mut *self.value.get() },
        })
    }

    pub fn borrow(&'static self) -> Guard<T> {
        self.try_borrow().expect("overlapping kernel state borrow")
    }

    /// Borrow the slot's value through a shared, read-only guard.
    ///
    /// This is the access mode for linked per-CPU cells: the guard serializes
    /// the bank, while each cell's `UnsafeCell` permits the documented raw
    /// handle operations.  No mutable whole-value reference is created.
    pub fn try_borrow_shared(&'static self) -> Option<SharedGuard<T>> {
        self.busy
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()?;
        // SAFETY: the busy guard excludes every other guard, including a
        // mutable Guard.  The slot is static and its value remains allocated.
        Some(SharedGuard {
            busy: &self.busy,
            value: unsafe { &*self.value.get() },
        })
    }

    pub fn borrow_shared(&'static self) -> SharedGuard<T> {
        self.try_borrow_shared()
            .expect("overlapping kernel state borrow")
    }
}

/// A read-only guard for linked storage.  It deliberately has no `DerefMut`.
pub struct SharedGuard<T: 'static> {
    busy: &'static AtomicBool,
    value: &'static T,
}

impl<T> Deref for SharedGuard<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.value
    }
}

impl<T> Drop for SharedGuard<T> {
    fn drop(&mut self) {
        self.busy.store(false, Ordering::Release);
    }
}

/// References obtained via deref cannot outlive this guard.
///
/// ```compile_fail
/// let _: &'static mut _ = &mut *rcu::gp::gp_state();
/// ```
pub struct Guard<T: 'static> {
    busy: &'static AtomicBool,
    value: &'static mut T,
}
impl<T> Deref for Guard<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.value
    }
}
impl<T> DerefMut for Guard<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.value
    }
}
impl<T> Drop for Guard<T> {
    fn drop(&mut self) {
        self.busy.store(false, Ordering::Release);
    }
}
