// SPDX-License-Identifier: GPL-2.0-only
//! Owned dynamic per-CPU areas and their typed access boundary.
//!
//! A dynamic allocation has one per-CPU object size, but its backing is
//! replicated for every possible CPU.  `PerCpuArea` records the identities
//! needed by the allocator and the address resolver needed by typed users;
//! it does not own a Rust allocation or borrow a temporary table.

use core::ops::{Index, IndexMut};

/// An invalid dynamic-area address or access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PerCpuAreaError {
    CpuOutOfRange,
    OffsetOverflow,
    AlreadyDynamic,
    ObjectTooLarge,
    Misaligned,
}

/// The allocator identity and address mapping of one dynamic per-CPU area.
///
/// `mapped_base` is the actual unit-zero address of the allocation.  The
/// optional `unit_offsets` table contains one `u64` offset per possible CPU;
/// when it is null, `unit_stride` is used instead.  The table must remain
/// alive for every use of this descriptor.  `chunk` and `off` identify the
/// allocator extent for `free_percpu`; `token` is the per-CPU pointer value
/// returned by `__addr_to_pcpu_ptr`.
///
/// # Safety
///
/// The caller must keep the chunk, its maps, and the unit-offset table alive
/// for the complete lifetime of this descriptor.  Every table entry must be
/// a valid offset for the corresponding CPU's mapped allocation, and the
/// mapped extent must contain `size` writable bytes for every possible CPU.
/// The ranges must be disjoint, non-null, exclusively owned and independent
/// of the descriptor and its immutable, aligned offset table. All addresses
/// must retain exposed provenance for their allocations until release.
#[derive(Debug)]
pub struct PerCpuArea {
    token: u64,
    mapped_base: u64,
    unit_offsets: u64,
    unit_stride: u64,
    nr_cpus: u32,
    size: u64,
    chunk: u64,
    off: i32,
}

impl PerCpuArea {
    /// Construct an area descriptor from live allocator identities.
    ///
    /// # Safety
    ///
    /// See the type-level lifetime and extent contract.  In particular, a
    /// null `unit_offsets` pointer selects the contiguous-stride mapping;
    /// a non-null pointer must reference `nr_cpus` readable `u64` entries.
    #[allow(clippy::too_many_arguments)]
    pub const unsafe fn new(
        token: u64,
        mapped_base: u64,
        unit_offsets: u64,
        unit_stride: u64,
        nr_cpus: u32,
        size: u64,
        chunk: u64,
        off: i32,
    ) -> Self {
        Self {
            token,
            mapped_base,
            unit_offsets,
            unit_stride,
            nr_cpus,
            size,
            chunk,
            off,
        }
    }

    /// The per-CPU pointer token returned to the caller.
    pub fn token(&self) -> u64 {
        self.token
    }

    /// Actual unit-zero mapped address of the allocation.
    pub fn mapped_base(&self) -> u64 {
        self.mapped_base
    }

    /// Bytes in each possible CPU's object.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Number of possible CPUs represented by this area.
    pub fn nr_cpus(&self) -> u32 {
        self.nr_cpus
    }

    /// The allocator chunk identity used for release.
    pub fn chunk(&self) -> u64 {
        self.chunk
    }

    /// Byte offset of the allocation within `chunk`.
    pub fn off(&self) -> i32 {
        self.off
    }

    /// Resolve one possible CPU's actual mapped address.
    pub fn cpu_addr(&self, cpu: u32) -> Result<u64, PerCpuAreaError> {
        if cpu >= self.nr_cpus {
            return Err(PerCpuAreaError::CpuOutOfRange);
        }
        let offset = if self.unit_offsets == 0 {
            (cpu as u64)
                .checked_mul(self.unit_stride)
                .ok_or(PerCpuAreaError::OffsetOverflow)?
        } else {
            // SAFETY: the unsafe constructor requires a live table with
            // `nr_cpus` entries; the range check above bounds the index.
            unsafe { core::ptr::read((self.unit_offsets as *const u64).add(cpu as usize)) }
        };
        self.mapped_base
            .checked_add(offset)
            .ok_or(PerCpuAreaError::OffsetOverflow)
    }
}

/// A per-CPU array with an inline host-model fallback and an optional
/// dynamically allocated backing area.
///
/// The array is deliberately not `Clone` or `Copy`: a dynamic area has one
/// owner and must be moved or released, never duplicated.  Indexing a dynamic
/// array returns a reference into the mapped per-CPU object.  The unsafe
/// constructor's lifetime contract therefore covers every reference returned
/// by `Index` and `IndexMut` for as long as the array owner keeps the area.
pub struct PerCpuArray<T, const N: usize> {
    inline: [T; N],
    area: Option<PerCpuArea>,
}

impl<T, const N: usize> PerCpuArray<T, N> {
    /// Construct an inline array without dynamic backing.
    pub const fn new(inline: [T; N]) -> Self {
        Self { inline, area: None }
    }

    /// Move to dynamic storage only after validating every destination.
    /// On failure neither the inline array nor the allocation has changed.
    /// Copying the inline values initializes types for which zero is invalid.
    ///
    /// ```compile_fail,E0277
    /// use percpu::{PerCpuArea, PerCpuArray};
    /// fn attach(area: PerCpuArea) {
    ///     let mut owned = PerCpuArray::new([String::new()]);
    ///     owned.try_set_area(area).unwrap();
    /// }
    /// ```
    pub fn try_set_area(&mut self, area: PerCpuArea) -> Result<(), (PerCpuArea, PerCpuAreaError)>
    where
        T: Copy,
    {
        if self.area.is_some() {
            return Err((area, PerCpuAreaError::AlreadyDynamic));
        }
        if N > area.nr_cpus() as usize {
            return Err((area, PerCpuAreaError::CpuOutOfRange));
        }
        if area.size() < core::mem::size_of::<T>() as u64 {
            return Err((area, PerCpuAreaError::ObjectTooLarge));
        }
        for cpu in 0..N {
            if let Err(error) = Self::slot(&area, cpu) {
                return Err((area, error));
            }
        }
        for (cpu, value) in self.inline.iter().enumerate() {
            let slot = Self::slot(&area, cpu).expect("validated immutable CPU mapping");
            // SAFETY: preflight covered every aligned destination and its
            // extent. The owner guarantees disjoint exclusive storage.
            // Write without reading uninitialized bytes or dropping a T.
            unsafe { slot.write(*value) };
        }
        self.area = Some(area);
        Ok(())
    }

    fn slot(area: &PerCpuArea, index: usize) -> Result<*mut T, PerCpuAreaError> {
        let address = usize::try_from(area.cpu_addr(index as u32)?)
            .map_err(|_| PerCpuAreaError::OffsetOverflow)?;
        address
            .checked_add(core::mem::size_of::<T>())
            .ok_or(PerCpuAreaError::OffsetOverflow)?;
        if address == 0 || !address.is_multiple_of(core::mem::align_of::<T>()) {
            return Err(PerCpuAreaError::Misaligned);
        }
        Ok(address as *mut T)
    }

    /// Detach the allocation for release, keeping the latest CPU values
    /// available to the inline owner if it is used or attached again.
    pub fn take_area(&mut self) -> Option<PerCpuArea>
    where
        T: Copy,
    {
        self.area.as_ref()?;
        for cpu in 0..N {
            self.inline[cpu] = self[cpu];
        }
        self.area.take()
    }

    /// Borrow the dynamic area descriptor, if present.
    pub fn area(&self) -> Option<&PerCpuArea> {
        self.area.as_ref()
    }

    /// Whether this array uses dynamic rather than inline backing.
    pub fn is_dynamic(&self) -> bool {
        self.area.is_some()
    }

    /// Iterate over the possible CPU objects in index order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        (0..N).map(|index| &self[index])
    }

    /// Return a raw pointer to one element without forming an intermediate
    /// reference through a raw owner pointer.
    pub fn ptr(&self, index: usize) -> *const T {
        if self.area.is_some() {
            self.dynamic_ptr(index)
        } else {
            core::ptr::addr_of!(self.inline[index])
        }
    }

    /// Return a mutable raw pointer to one element.
    pub fn ptr_mut(&mut self, index: usize) -> *mut T {
        if self.area.is_some() {
            self.dynamic_ptr(index)
        } else {
            core::ptr::addr_of_mut!(self.inline[index])
        }
    }

    fn dynamic_ptr(&self, index: usize) -> *mut T {
        assert!(index < N, "per-CPU array index out of bounds");
        let area = self.area.as_ref().expect("dynamic area missing");
        Self::slot(area, index).expect("validated immutable CPU mapping")
    }
}

impl<T, const N: usize> Index<usize> for PerCpuArray<T, N> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        if self.area.is_some() {
            // SAFETY: attachment validated and initialized all N slots;
            // the area owner keeps the mapped object alive for this borrow.
            unsafe { &*self.dynamic_ptr(index) }
        } else {
            &self.inline[index]
        }
    }
}

impl<T, const N: usize> IndexMut<usize> for PerCpuArray<T, N> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        if self.area.is_some() {
            // SAFETY: as above.  The array's exclusive borrow prevents
            // simultaneous inline or dynamic access through this owner.
            unsafe { &mut *self.dynamic_ptr(index) }
        } else {
            &mut self.inline[index]
        }
    }
}

impl<T: core::fmt::Debug, const N: usize> core::fmt::Debug for PerCpuArray<T, N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PerCpuArray")
            .field("inline", &self.inline)
            .field("area", &self.area)
            .finish()
    }
}
