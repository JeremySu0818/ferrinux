// SPDX-License-Identifier: GPL-2.0-only
//! The public `kmalloc` family (include/linux/slab.h,
//! mm/slub.c:5475-5522, 6963-7060): `kmalloc`,
//! `kmalloc_node`, `kzalloc`, `kmalloc_array`, `kcalloc`,
//! `krealloc`.
//!
//! The allocation core is [`crate::sheaf::kmalloc_charge`]
//! (`__do_kmalloc_node`); this module adds the public
//! entry discipline: the `!size` → `ZERO_SIZE_PTR` gate
//! (before the charge, which fails loud on 0), the
//! `__GFP_ZERO` flag + slab-object zeroing, the
//! `kmalloc_array` overflow → NULL gate, and the
//! `krealloc` preserve / alloc-copy-free decision.
//!
//! Allocation zeroing and `krealloc` copies are performed through the backing
//! for both slab objects (the complete cache `object_size`) and large
//! allocations (the complete order span). Slab copies retain the owning-slab
//! extent checks; large copies use the checked direct-map page window.

use buddy::BuddyObjModel;

use crate::geometry::{PAGE_SHIFT, PAGE_SIZE};
use crate::ksize::ZERO_SIZE_PTR;
use crate::sheaf::{kmalloc_charge_tracked, ChargedObject, SlubState};
use crate::slab::{SlabError, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT};
use crate::{gfp, large};

/// `kmalloc_node(size, flags, node)` (slab.h:1054+):
/// `!size` → `ZERO_SIZE_PTR`; the large branch; else the
/// `__do_kmalloc_node` charge.
#[allow(clippy::too_many_arguments)]
pub fn kmalloc_node(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    size: u32,
    gfp: u32,
    node: i32,
) -> Result<Option<u64>, SlabError> {
    if size == 0 {
        return Ok(Some(ZERO_SIZE_PTR));
    }
    let Some(charged) =
        kmalloc_charge_tracked(state, model, zonelist, size, gfp, SLAB_ALLOC_DEFAULT, node)?
    else {
        return Ok(None);
    };
    if let Err(error) = zero_if_requested(state, model, charged, gfp) {
        // The allocation has not been published to the caller.  Release it
        // through its tracked owner; if that release also fails, abort loudly
        // rather than returning an error while losing the only handle.
        if let Err(cleanup_error) =
            large::kfree(state, model, zonelist, charged.cache_id, charged.addr)
        {
            panic!("kmalloc zeroing rollback failed after {error:?}: {cleanup_error:?}");
        }
        return Err(error);
    }
    Ok(Some(charged.addr))
}

/// `kmalloc(size, flags)` (slab.h:1056): the BSP-node
/// `kmalloc_node`.
pub fn kmalloc(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    size: u32,
    gfp: u32,
) -> Result<Option<u64>, SlabError> {
    kmalloc_node(state, model, zonelist, size, gfp, NUMA_NO_NODE)
}

/// `kzalloc(size, flags)` (slab.h:1321): `kmalloc` with
/// `__GFP_ZERO` added.
pub fn kzalloc(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    size: u32,
    gfp: u32,
) -> Result<Option<u64>, SlabError> {
    kmalloc(state, model, zonelist, size, gfp | gfp::GFP_ZERO)
}

/// `kmalloc_array(n, size, flags)` (slab.h:1205-1213):
/// `check_mul_overflow` → NULL; else `kmalloc(n * size)`.
pub fn kmalloc_array(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    n: u32,
    size: u32,
    gfp: u32,
) -> Result<Option<u64>, SlabError> {
    let Some(bytes) = (n as u64)
        .checked_mul(size as u64)
        .filter(|&b| b <= u32::MAX as u64)
    else {
        return Ok(None);
    };
    kmalloc(state, model, zonelist, bytes as u32, gfp)
}

/// `kcalloc(n, size, flags)` (slab.h:1266): `kmalloc_array`
/// with `__GFP_ZERO` added.
pub fn kcalloc(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    n: u32,
    size: u32,
    gfp: u32,
) -> Result<Option<u64>, SlabError> {
    kmalloc_array(state, model, zonelist, n, size, gfp | gfp::GFP_ZERO)
}

/// `krealloc(p, new_size, flags)` (slub.c:6963-7060,
/// align 1): `!new_size` frees and returns `ZERO_SIZE_PTR`;
/// NULL/`ZERO_SIZE_PTR` behaves like `kmalloc`; a fitting
/// allocation is preserved; a larger one allocates, copies
/// `min(new_size, orig_size ?: ks)` bytes, and frees the old
/// object. The `__GFP_THISNODE` node check is inert
/// (single node). Both slab and large objects use the same
/// allocate-copy-free ownership sequence.
#[allow(clippy::too_many_arguments)]
pub fn krealloc(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    p: u64,
    new_size: u32,
    gfp: u32,
) -> Result<Option<u64>, SlabError> {
    if new_size == 0 {
        if p != 0 && p != ZERO_SIZE_PTR {
            // Resolve the owning cache for the slab branch.
            let cache_id = match crate::sheaf::virt_to_slab(model, p) {
                Ok(base_pfn) => crate::slabmem::cache_id(model, base_pfn)?,
                Err(SlabError::SlabNotFound(_)) => 0, // the large branch
                Err(e) => return Err(e),
            };
            large::kfree(state, model, zonelist, cache_id, p)?;
        }
        return Ok(Some(ZERO_SIZE_PTR));
    }
    if p == 0 || p == ZERO_SIZE_PTR {
        return kmalloc(state, model, zonelist, new_size, gfp);
    }
    // The capacity (ks) and the copy's orig_size. In the pinned golden
    // config `slub_debug_orig_size` is false, so slab `get_orig_size` is
    // `object_size`; large objects leave `orig_size` zero and use `ks` =
    // `page_size(page)`.
    let (ks, is_slab, old_slab) = match crate::sheaf::virt_to_slab(model, p) {
        Ok(base_pfn) => {
            // The owning cache's object_size (the bucket size).
            let cache_id = crate::slabmem::cache_id(model, base_pfn)?;
            let object_size = state.registry.get(cache_id)?.object_size;
            (object_size, true, Some(base_pfn))
        }
        Err(SlabError::SlabNotFound(_)) => match state.large_kmalloc.base_at(p >> 12) {
            Some((_, order)) => (PAGE_SIZE << order, false, None),
            None => return Err(SlabError::KreallocUnknownObject(p)),
        },
        Err(e) => return Err(e),
    };
    if new_size <= ks {
        // The old object fits: preserve it (no free, no copy).  With
        // __GFP_ZERO, clear only the spare tail; the requested prefix keeps
        // its old bytes.  The helpers preflight the whole tail before writing.
        if gfp & gfp::GFP_ZERO != 0 && new_size < ks {
            let zero_start = p
                .checked_add(new_size as u64)
                .ok_or(SlabError::BackingOutOfRange(p, ks as usize))?;
            let zero_len = (ks - new_size) as usize;
            if is_slab {
                crate::slabmem::zero_bytes(model, zero_start, zero_len)?;
            } else {
                zero_window(model, zero_start, zero_len)?;
            }
        }
        return Ok(Some(p));
    }
    if let Some(base_pfn) = old_slab {
        // The first __slab_free underflow check is before any mutation. Reject
        // that invalid old-object state before allocating a replacement; later
        // old-free failures still require their own ownership contract.
        if crate::slabmem::inuse(model, base_pfn)? == 0 {
            return Err(SlabError::InuseUnderflow(0, 1));
        }
    }
    // alloc_new: allocate, copy min(new_size, orig_size ?: ks) bytes,
    // then free the old object (only on success).
    let Some(new) = kmalloc(state, model, zonelist, new_size, gfp)? else {
        return Ok(None);
    };
    // `kmalloc_charge_tracked` selects the large branch at exactly this
    // threshold. Keeping the selection here avoids another fallible lookup
    // after the replacement has been published to its owner.
    let new_is_slab = new_size <= crate::kmalloc::KMALLOC_MAX_CACHE_SIZE;
    if let Err(copy_error) = copy_backing(
        model,
        p,
        new,
        core::cmp::min(new_size, ks),
        is_slab,
        new_is_slab,
    ) {
        if new != p {
            free_replacement(state, model, zonelist, new)?;
        }
        return Err(copy_error);
    }
    if new != p {
        // The outer pinned wrapper frees a distinct old object after a
        // successful copy. Resolve either owner through the same dispatch;
        // a later old-free failure remains caller-visible and is not rolled
        // back here.
        free_replacement(state, model, zonelist, p)?;
    }
    Ok(Some(new))
}

/// Release an object through the same ownership dispatch as `kfree`.
///
/// Used for a replacement whose copy failed and for the distinct old object
/// after a successful copy. The caller retains the relevant ownership and
/// error contract; this helper does not roll back either object.
fn free_replacement(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    object: u64,
) -> Result<(), SlabError> {
    let cache_id = match crate::sheaf::virt_to_slab(model, object) {
        Ok(base_pfn) => crate::slabmem::cache_id(model, base_pfn)?,
        Err(SlabError::SlabNotFound(_)) => {
            if state.large_kmalloc.base_at(object >> PAGE_SHIFT).is_none() {
                return Err(SlabError::KreallocUnknownObject(object));
            }
            0 // the recorded large-allocation branch
        }
        Err(e) => return Err(e),
    };
    large::kfree(state, model, zonelist, cache_id, object)
}

/// Apply the allocation-side `__GFP_ZERO` contract through backing.
///
/// Slab allocations clear the cache's complete `object_size`, as
/// `slab_post_alloc_hook` does, rather than only the requested bytes.  Large
/// allocations clear the complete order span selected by the buddy, matching
/// `post_alloc_hook` when KASAN is disabled.  The tracked cache id keeps the
/// owner available for the caller's cleanup if either operation fails.
fn zero_if_requested(
    state: &SlubState,
    model: &mut BuddyObjModel<'_>,
    charged: ChargedObject,
    gfp: u32,
) -> Result<(), SlabError> {
    if gfp & gfp::GFP_ZERO == 0 {
        return Ok(());
    }
    if charged.cache_id == crate::sheaf::KMALLOC_CACHE_MISSING {
        let (base_pfn, order) = state
            .large_kmalloc
            .base_at(charged.addr >> PAGE_SHIFT)
            .ok_or(SlabError::SlabNotFound(charged.addr))?;
        let start = base_pfn << PAGE_SHIFT;
        let len = (PAGE_SIZE as usize) << order;
        zero_window(model, start, len)
    } else {
        let object_size = state.registry.get(charged.cache_id)?.object_size as usize;
        crate::slabmem::zero_bytes(model, charged.addr, object_size)
    }
}

/// Zero a buddy-backed range after checking the complete window extent.
fn zero_window(model: &mut BuddyObjModel<'_>, addr: u64, len: usize) -> Result<(), SlabError> {
    if !model.page_data.covers(addr, len) {
        return Err(SlabError::BackingOutOfRange(addr, len));
    }
    model
        .page_data
        .fill_bytes(addr, len, 0)
        .ok_or(SlabError::BackingOutOfRange(addr, len))?;
    Ok(())
}

/// Byte copy between two backed objects (the
/// `memcpy(ret, p, min(new_size, orig_size ?: ks))` of
/// `__do_krealloc`'s alloc_new path). Slab endpoints retain their owning-slab
/// extent checks. Large endpoints are direct-map page ranges, so their checked
/// `PageData` window is the corresponding memory access; each chunk is
/// all-or-nothing on a window miss.
fn copy_backing(
    model: &mut BuddyObjModel<'_>,
    src: u64,
    dst: u64,
    len: u32,
    src_is_slab: bool,
    dst_is_slab: bool,
) -> Result<(), SlabError> {
    let mut remaining = len as usize;
    let mut off = 0usize;
    while remaining > 0 {
        let chunk = remaining.min(256);
        let src = src
            .checked_add(off as u64)
            .ok_or(SlabError::BackingOutOfRange(src, chunk))?;
        let dst = dst
            .checked_add(off as u64)
            .ok_or(SlabError::BackingOutOfRange(dst, chunk))?;
        let mut buf = [0u8; 256];
        if src_is_slab {
            crate::slabmem::read_into(model, src, &mut buf[..chunk])?;
        } else {
            model
                .page_data
                .read_bytes(src, &mut buf[..chunk])
                .ok_or(SlabError::BackingOutOfRange(src, chunk))?;
        }
        if dst_is_slab {
            crate::slabmem::write_bytes(model, dst, &buf[..chunk])?;
        } else {
            model
                .page_data
                .write_bytes(dst, &buf[..chunk])
                .ok_or(SlabError::BackingOutOfRange(dst, chunk))?;
        }
        off += chunk;
        remaining -= chunk;
    }
    Ok(())
}
