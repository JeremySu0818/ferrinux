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
use crate::sheaf::{
    kmalloc_charge_tracked, ChargedObject, KreallocPending, KreallocPendingStage, SlabFreeState,
    SlubState,
};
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
    // A previous error may have left a private replacement or an old-free
    // transition unresolved. Never overwrite that record with a new operation.
    if state.pending_krealloc.is_some() {
        return resume_pending(state, model, zonelist, p, new_size, gfp);
    }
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
    let (ks, is_slab) = match crate::sheaf::virt_to_slab(model, p) {
        Ok(base_pfn) => {
            // The owning cache's object_size (the bucket size).
            let cache_id = crate::slabmem::cache_id(model, base_pfn)?;
            let object_size = state.registry.get(cache_id)?.object_size;
            (object_size, true)
        }
        Err(SlabError::SlabNotFound(_)) => match state.large_kmalloc.base_at(p >> 12) {
            Some((_, order)) => (PAGE_SIZE << order, false),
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
    // Reject a late old-free precondition failure before allocating a
    // replacement. The same check is repeated after the copy because the
    // replacement allocation can change PCP and sheaf state.
    preflight_kfree(state, model, p)?;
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
            return fail_with_replacement(
                state, model, zonelist, p, new, new_size, gfp, copy_error,
            );
        }
        return Err(copy_error);
    }
    if new != p {
        // The outer pinned wrapper frees a distinct old object after a
        // successful copy. Recheck all currently known preconditions before
        // entering that fallible model transition.
        if let Err(old_free_error) = preflight_kfree(state, model, p) {
            return fail_with_replacement(
                state,
                model,
                zonelist,
                p,
                new,
                new_size,
                gfp,
                old_free_error,
            );
        }
        if let Err(old_free_error) = free_replacement(state, model, zonelist, p) {
            // The free was entered after the copy. It may have transferred
            // sheaf, freelist, PCP, or buddy state before failing. Retain both
            // identities and refuse a blind retry instead of losing `new` or
            // freeing the old object twice.
            state.pending_krealloc = Some(KreallocPending {
                old: p,
                replacement: new,
                new_size,
                gfp,
                stage: KreallocPendingStage::OldFreeStarted,
                original_error: old_free_error,
                cleanup_error: None,
            });
            return Err(old_free_error);
        }
    }
    Ok(Some(new))
}

/// The owner resolved before a model free or its read-only preflight.
#[derive(Clone, Copy, Debug)]
enum FreeOwner {
    Slab { cache_id: u32, base_pfn: u64 },
    Large { base_pfn: u64, order: u32 },
}

fn free_owner(
    state: &SlubState,
    model: &BuddyObjModel<'_>,
    object: u64,
) -> Result<FreeOwner, SlabError> {
    match crate::sheaf::virt_to_slab(model, object) {
        Ok(base_pfn) => Ok(FreeOwner::Slab {
            cache_id: crate::slabmem::cache_id(model, base_pfn)?,
            base_pfn,
        }),
        Err(SlabError::SlabNotFound(_)) => state
            .large_kmalloc
            .base_at(object >> PAGE_SHIFT)
            .map(|(base_pfn, order)| FreeOwner::Large { base_pfn, order })
            .ok_or(SlabError::KreallocUnknownObject(object)),
        Err(e) => Err(e),
    }
}

/// Read-only checks for the currently known fallible legs of a single-object
/// `kfree`. This is deliberately not a claim that every later intrusive
/// sheaf, list, RCU, or buddy transition is atomic. A failure here occurs
/// before the caller enters the free and can therefore be retried after
/// repairing the model state.
fn preflight_kfree(
    state: &mut SlubState,
    model: &BuddyObjModel<'_>,
    object: u64,
) -> Result<(), SlabError> {
    match free_owner(state, model, object)? {
        FreeOwner::Large { base_pfn, order } => model
            .preflight_free_frozen_pages(base_pfn, order)
            .map_err(SlabError::Buddy),
        FreeOwner::Slab { cache_id, base_pfn } => {
            let cache = *state.registry.get(cache_id)?;
            let index = crate::slab::object_index(base_pfn, cache.size, object)?;
            let objects = crate::slabmem::objects(model, base_pfn)?;
            if index >= objects || index as usize >= crate::slab::MAX_OBJS_PER_SLAB {
                return Err(SlabError::ObjectIndexOutOfRange(index));
            }
            let inuse = crate::slabmem::inuse(model, base_pfn)?;
            if inuse == 0 {
                return Err(SlabError::InuseUnderflow(0, 1));
            }
            let new_inuse = inuse - 1;
            let was_full = crate::slabmem::freelist_head(model, base_pfn)? == -1;
            let on_partial = crate::slabmem::on_partial(model, base_pfn)?;
            if new_inuse == 0
                && (was_full || on_partial)
                && state.node_lists[cache_id as usize].partial_len() >= cache.min_partial as usize
            {
                crate::slab::preflight_free_page_zone(model, base_pfn)?;
                if cache.flags & crate::cache::SLAB_TYPESAFE_BY_RCU != 0 {
                    state.validate_slab_defer_rcu(model, base_pfn)?;
                }
            }
            Ok(())
        }
    }
}

/// Inspect an unresolved `krealloc` ownership record without exposing mutable
/// allocator storage. The record contains both object identities and both
/// errors; it is not a Linux ABI object.
pub fn pending_krealloc(state: &SlubState) -> Option<KreallocPending> {
    state.pending_krealloc
}

/// Transfer an unresolved ownership record to the caller without changing the
/// allocator. The caller must inspect the stage and resolve both object
/// identities before dropping the record; this is the explicit recovery
/// boundary for a free that may already have partially committed.
pub fn take_pending_krealloc(state: &mut SlubState) -> Option<KreallocPending> {
    state.pending_krealloc.take()
}

fn pending_identity_error(pending: &KreallocPending) -> SlabError {
    SlabError::KreallocPending(pending.old, pending.replacement)
}

/// Retry only a replacement cleanup that has not entered the fallible free.
/// Once a free has started, its partial effects are not guessed at: the
/// pending record remains available and a blind retry is rejected.
fn resume_pending(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    p: u64,
    new_size: u32,
    gfp: u32,
) -> Result<Option<u64>, SlabError> {
    let pending = state
        .pending_krealloc
        .expect("pending krealloc checked by caller");
    if pending.old != p || pending.new_size != new_size || pending.gfp != gfp {
        return Err(pending_identity_error(&pending));
    }
    match pending.stage {
        KreallocPendingStage::OldFreeStarted | KreallocPendingStage::Cleanup { started: true } => {
            Err(pending_identity_error(&pending))
        }
        KreallocPendingStage::Cleanup { started: false } => {
            if let Err(error) = preflight_kfree(state, model, pending.replacement) {
                let mut updated = pending;
                updated.cleanup_error = Some(error);
                state.pending_krealloc = Some(updated);
                return Err(error);
            }
            let mut started = pending;
            started.stage = KreallocPendingStage::Cleanup { started: true };
            state.pending_krealloc = Some(started);
            match free_replacement(state, model, zonelist, pending.replacement) {
                Ok(()) => {
                    state.pending_krealloc = None;
                    Err(pending.original_error)
                }
                Err(error) => {
                    let mut updated = started;
                    updated.cleanup_error = Some(error);
                    state.pending_krealloc = Some(updated);
                    Err(error)
                }
            }
        }
    }
}

/// Abort after a copy or a preflight failure while retaining the old object
/// and the replacement identity. Cleanup success returns the original error;
/// cleanup failure leaves a retryable record when the free had not started.
#[allow(clippy::too_many_arguments)]
fn fail_with_replacement(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    old: u64,
    replacement: u64,
    new_size: u32,
    gfp: u32,
    error: SlabError,
) -> Result<Option<u64>, SlabError> {
    state.pending_krealloc = Some(KreallocPending {
        old,
        replacement,
        new_size,
        gfp,
        stage: KreallocPendingStage::Cleanup { started: false },
        original_error: error,
        cleanup_error: None,
    });
    resume_pending(state, model, zonelist, old, new_size, gfp)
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
    let cache_id = match free_owner(state, model, object)? {
        FreeOwner::Slab { cache_id, .. } => cache_id,
        FreeOwner::Large { .. } => 0,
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
