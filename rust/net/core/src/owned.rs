//! Fallible, reference-counted owned byte storage for netlink messages.
//!
//! Stable `Arc::try_new` is not available in this toolchain.  This module
//! therefore keeps the allocation and its refcount in one fallibly reserved
//! `Vec<usize>` block.  The block starts with a `SharedHeader`; message bytes
//! follow it.  Construction initializes every element before the `Vec` is
//! forgotten.  Each handle owns one strong reference.  Cloning increments the
//! atomic count, and the final drop reconstructs the original `Vec<usize>`
//! with its recorded length and capacity so the allocation is released exactly
//! once.
//!
//! # Safety invariants
//!
//! * `base` is the pointer returned by the original `Vec<usize>` allocation.
//!   It remains allocated until the final strong reference is dropped.
//! * The header is initialized before any handle is returned.  Its capacity
//!   describes the complete initialized allocation, not just the message
//!   prefix.  The trailing elements are zero-initialized as well.
//! * Bytes between `size_of::<SharedHeader>()` and `len` are initialized by
//!   the message constructor before publication.  Published bytes are never
//!   mutated.  `as_bytes_mut` is restricted to the unique owner and checks the
//!   count before creating a mutable slice.
//! * A cloned handle keeps the allocation alive.  Borrowed slices cannot
//!   outlive their handle under Rust's borrowing rules; `mem::forget` is not
//!   used to manufacture additional owners.
//! * The refcount uses checked updates.  Overflow and underflow are model
//!   violations, not silently wrapped ownership transitions.

#![allow(unsafe_code)]

use alloc::vec::Vec;
use core::sync::atomic::{AtomicUsize, Ordering};
use core::{mem, ptr::NonNull, slice};

#[repr(C)]
struct SharedHeader {
    refs: AtomicUsize,
    capacity_items: usize,
}

#[derive(Debug)]
pub(crate) struct SharedMessageRef {
    base: NonNull<usize>,
    len: usize,
}

impl SharedMessageRef {
    /// Allocate and initialize a block with room for `len` message bytes.
    /// `None` is the allocation/overflow failure returned as `ENOMEM` by the
    /// netlink constructor.  No handle is published before initialization.
    pub(crate) fn new(len: usize) -> Option<Self> {
        let word = mem::size_of::<usize>();
        let total = mem::size_of::<SharedHeader>().checked_add(len)?;
        let items = total.checked_add(word - 1)? / word;
        let mut storage = Vec::<usize>::new();
        storage.try_reserve_exact(items).ok()?;
        let capacity = storage.capacity();
        // Initialize the complete capacity so the final from_raw_parts
        // reconstruction has a valid length as well as a valid allocation.
        storage.resize(capacity, 0);
        let base = NonNull::new(storage.as_mut_ptr())?;

        // SAFETY: `Vec<usize>` has the same alignment as `SharedHeader` (both
        // contain only usize/AtomicUsize fields), and `capacity` elements were
        // initialized above.  The header fits in the reserved prefix.
        unsafe {
            base.as_ptr().cast::<SharedHeader>().write(SharedHeader {
                refs: AtomicUsize::new(1),
                capacity_items: capacity,
            });
        }
        // Ownership of the raw allocation is now represented by the handle;
        // the final Drop reconstructs this exact Vec allocation.
        mem::forget(storage);
        Some(Self { base, len })
    }

    fn header(&self) -> &SharedHeader {
        // SAFETY: every handle owns a live reference to the initialized header.
        unsafe { &*self.base.as_ptr().cast::<SharedHeader>() }
    }

    fn data_ptr(&self) -> *mut u8 {
        // SAFETY: the header prefix is within the live allocation, and the
        // constructor reserved the complete header + message extent.
        unsafe { (self.base.as_ptr() as *mut u8).add(mem::size_of::<SharedHeader>()) }
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        // SAFETY: this handle owns a reference, so the allocation and all
        // initialized message bytes remain live for the returned borrow.
        unsafe { slice::from_raw_parts(self.data_ptr(), self.len) }
    }

    pub(crate) fn as_bytes_mut(&mut self) -> &mut [u8] {
        // A mutable slice is sound only when no cloned handle can observe the
        // bytes.  This method is private to construction and ACK filling.
        assert_eq!(
            self.header().refs.load(Ordering::Acquire),
            1,
            "shared message bytes are not uniquely owned"
        );
        // SAFETY: the count proves uniqueness, and the constructor initialized
        // the complete message extent before this mutable borrow is exposed.
        unsafe { slice::from_raw_parts_mut(self.data_ptr(), self.len) }
    }
}

impl Clone for SharedMessageRef {
    fn clone(&self) -> Self {
        self.header()
            .refs
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |refs| {
                refs.checked_add(1)
            })
            .expect("shared message refcount overflow");
        Self {
            base: self.base,
            len: self.len,
        }
    }
}

impl Drop for SharedMessageRef {
    fn drop(&mut self) {
        let header = self.header();
        let previous = header
            .refs
            .try_update(Ordering::AcqRel, Ordering::Acquire, |refs| {
                refs.checked_sub(1)
            })
            .expect("shared message refcount underflow");
        if previous == 1 {
            let capacity = header.capacity_items;
            let base = self.base.as_ptr();
            // SAFETY: this is the final strong reference.  The original Vec
            // had `capacity` initialized usize elements and the same pointer;
            // reconstructing it releases the block exactly once.  No header
            // access occurs after this deallocation.
            unsafe { drop(Vec::from_raw_parts(base, capacity, capacity)) };
        }
    }
}
