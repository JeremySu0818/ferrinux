// SPDX-License-Identifier: GPL-2.0-only
//! Private four-level page tables for the first x86-64 address space.
//! Only the entry image is shared with the supervisor. The kernel root
//! keeps the direct map and mirrors the lower half at a supervisor alias.

use super::{access_ok, PAGE_SIZE, PMD_SHIFT, PTE_NX, PTE_PRESENT, PTE_PS, PTE_RW, PTE_USER};

const MASK: u64 = 0x000f_ffff_ffff_f000;
const TABLE: u64 = PTE_PRESENT | PTE_RW | PTE_USER;
pub const ALIAS: usize = 0xffff_8000_0000_0000;

#[repr(C, align(4096))]
pub struct Page(pub [u64; 512]);

pub trait Frames {
    fn allocate(&mut self) -> Option<&'static mut Page>;
    /// # Safety
    /// The frame must be returned to the allocator that supplied it,
    /// once, after removing all references and translations.
    unsafe fn release(&mut self, page: &'static mut Page);
}

#[derive(Debug, PartialEq, Eq)]
pub enum MapError {
    NoMemory,
    Invalid,
    Conflict,
}

pub struct InitMm<'a, F: Frames> {
    root: u64,
    frames: &'a mut F,
}

fn frame(frames: &mut impl Frames) -> Result<u64, MapError> {
    let page = frames.allocate().ok_or(MapError::NoMemory)?;
    page.0.fill(0);
    let address = page as *mut Page as u64;
    if address & MASK != address {
        // SAFETY: private frame, no other owner or installed translation.
        unsafe { frames.release(page) };
        return Err(MapError::Invalid);
    }
    Ok(address)
}

fn index(address: usize, shift: u32) -> usize {
    (address >> shift) & 511
}

/// # Safety
/// The entry holds a live frame returned by frame(), still exclusively
/// owned by the unpublished tree. All previous borrows must have ended.
unsafe fn owned(entry: u64) -> &'static mut Page {
    // SAFETY: frame exported a page-aligned pointer, flags are outside MASK.
    unsafe { &mut *((entry & MASK) as *mut Page) }
}

impl<'a, F: Frames> InitMm<'a, F> {
    pub fn new(frames: &'a mut F) -> Result<Self, MapError> {
        Ok(Self {
            root: frame(frames)?,
            frames,
        })
    }

    fn slot(&mut self, address: usize, level: u32) -> Result<&mut u64, MapError> {
        let mut table = self.root;
        for shift in [39, 30, PMD_SHIFT, 12] {
            // SAFETY: private root or a child installed below. Descend
            // only through owned tables, never a borrowed supervisor PMD.
            let entry = unsafe { &mut owned(table).0[index(address, shift)] };
            if shift == level {
                return Ok(entry);
            }
            if *entry == 0 {
                *entry = frame(self.frames)? | TABLE;
            } else if *entry & PTE_USER == 0 {
                return Err(MapError::Conflict);
            }
            table = *entry;
        }
        unreachable!()
    }

    /// Borrow a supervisor-only PMD for entry code, TSS and kernel stacks.
    /// Its page table remains owned by the kernel root.
    pub fn share_pmd(&mut self, address: usize, pmd: u64) -> Result<(), MapError> {
        if !access_ok(address, 1) || pmd & PTE_PRESENT == 0 {
            return Err(MapError::Invalid);
        }
        let slot = self.slot(address, PMD_SHIFT)?;
        if *slot != 0 {
            return Err(MapError::Conflict);
        }
        *slot = pmd & !PTE_USER;
        Ok(())
    }

    /// Install a whole page. A later MAP_FIXED reuses the private frame
    /// after clearing it, with no residual bytes or permission bits.
    pub fn map(
        &mut self,
        address: usize,
        bytes: &[u8],
        write: bool,
        exec: bool,
        readable: bool,
    ) -> Result<(), MapError> {
        if !address.is_multiple_of(PAGE_SIZE as usize)
            || !access_ok(address, PAGE_SIZE as usize)
            || bytes.len() > PAGE_SIZE as usize
        {
            return Err(MapError::Invalid);
        }
        let old = *self.slot(address, 12)?;
        let phys = if old == 0 {
            frame(self.frames)?
        } else {
            old & MASK
        };
        // SAFETY: an unshared leaf from frame(), never a supervisor PMD.
        // All byte patterns are valid in the aligned 4096-byte word array.
        let page = unsafe { owned(phys) };
        if old != 0 {
            page.0.fill(0);
        }
        // SAFETY: length checked above, no caller can borrow this frame.
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), page.0.as_mut_ptr().cast(), bytes.len())
        };
        let mut flags = PTE_USER;
        if readable || write || exec {
            flags |= PTE_PRESENT;
        }
        if write {
            flags |= PTE_RW;
        }
        if !exec {
            flags |= PTE_NX;
        }
        *self.slot(address, 12)? = phys | flags;
        Ok(())
    }

    pub fn permits(&self, address: usize, len: usize, write: bool) -> bool {
        // SAFETY: this borrow keeps all owned tables stable.
        unsafe { permits(self.root, address, len, write) }
    }

    /// Check whether publishing the lower-half aliases would overwrite a
    /// different existing supervisor mapping.  Existing entries are preserved
    /// by `publish_preserving`; a conflict is rejected before any mutation.
    pub fn check_publish(&self, upper: &[u64; 256]) -> Result<(), MapError> {
        // SAFETY: the root is live and exclusively owned by this unpublished
        // tree.  This is a read-only preflight; no child borrow escapes.
        let root = unsafe { &*((self.root & MASK) as *const Page) };
        for (dst, &src) in upper.iter().zip(&root.0) {
            if src == 0 {
                continue;
            }
            if *dst != 0 && (*dst & MASK) != (src & MASK) {
                return Err(MapError::Conflict);
            }
        }
        Ok(())
    }

    fn publish_impl(mut self, upper: &mut [u64; 256], preserve: bool) -> u64 {
        // SAFETY: unpublished, exclusive root. No child borrow survives.
        let root = unsafe { owned(self.root) };
        for (dst, &src) in upper.iter_mut().zip(&root.0) {
            if src == 0 && preserve {
                continue;
            }
            *dst = if src == 0 {
                0
            } else {
                (src & !PTE_USER) | PTE_NX
            };
        }
        core::mem::take(&mut self.root)
    }

    /// Transfer the tree to the permanent BSP init task. The supervisor
    /// aliases use the same children with U/S cleared at the root.
    pub fn publish(self, upper: &mut [u64; 256]) -> u64 {
        self.publish_impl(upper, false)
    }

    /// Publish while retaining existing kernel upper-half entries.  The
    /// preflight makes failure atomic: no alias is written before all
    /// conflicts have been excluded.
    pub fn publish_preserving(self, upper: &mut [u64; 256]) -> Result<u64, MapError> {
        self.check_publish(upper)?;
        Ok(self.publish_impl(upper, true))
    }
}

impl<F: Frames> Drop for InitMm<'_, F> {
    fn drop(&mut self) {
        fn release(frames: &mut impl Frames, entry: u64, level: u8) {
            // SAFETY: postorder walk of an unpublished, uniquely owned
            // tree. Only user entries denote owned children, even PROT_NONE.
            let page = unsafe { owned(entry) };
            if level != 0 {
                for &child in &page.0 {
                    if child & PTE_USER != 0 {
                        release(frames, child, level - 1);
                    }
                }
            }
            // SAFETY: private frame, no other owner or installed translation.
            unsafe { frames.release(page) };
        }
        if self.root != 0 {
            release(self.frames, self.root, 4);
        }
    }
}

/// Walk every touched leaf. A hole, a supervisor entry or a read-only
/// destination faults at the actual copy, including across PMD boundaries.
///
/// # Safety
/// root and all owned page tables must remain directly mapped and stable
/// for the walk. Only hardware accessed/dirty bits may change.
pub unsafe fn permits(root: u64, address: usize, len: usize, write: bool) -> bool {
    if len == 0 {
        return true;
    }
    if root == 0 || !access_ok(address, len) {
        return false;
    }
    let needed = PTE_USER | PTE_PRESENT | if write { PTE_RW } else { 0 };
    let mut pos = address & !(PAGE_SIZE as usize - 1);
    while pos < address + len {
        let mut table = root;
        for shift in [39, 30, PMD_SHIFT, 12] {
            // SAFETY: the root is live and every followed child is a
            // present owned table. A hardware walk may set A/D bits.
            let entry = unsafe {
                ((table & MASK) as *const u64)
                    .add(index(pos, shift))
                    .read_volatile()
            };
            if entry & needed != needed || entry & PTE_PS != 0 {
                return false;
            }
            table = entry;
        }
        pos += PAGE_SIZE as usize;
    }
    true
}
