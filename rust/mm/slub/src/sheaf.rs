// SPDX-License-Identifier: GPL-2.0-only
//! M-B.13c.2 — the sheaf layer + the alloc path + the free core the
//! alloc path calls (design §3.13).
//!
//! The sheaf-era object flow (the frozen baseline `mm/slub.c`):
//! the per-CPU sheaf layer (the `slab_sheaf` + the `slub_percpu_sheaves`
//! and the `node_barn`), the alloc path (`alloc_from_pcs` →
//! `__pcs_replace_empty_main` → the refill family → the partial chain →
//! `new_slab`/`___slab_alloc` → `slab_alloc_node`/`kmem_cache_alloc`),
//! the kmalloc charging (`__alloc_empty_sheaf` → `kmalloc_flags` →
//! `__do_kmalloc_node` recursion), and the free core the alloc path
//! calls (`sheaf_flush_unused` → `__kmem_cache_free_bulk` →
//! `build_detached_freelist` + `__slab_free`).
//!
//! DECOMPOSITION REFINEMENT (recorded this session — the source
//! analysis proved the c.2/c.3 leaf dependency CIRCULAR: the alloc
//! path's refill-failure flush calls `__kmem_cache_free_bulk`/
//! `__slab_free` (the free core), while the free path's
//! `__pcs_install_empty_sheaf` calls `alloc_empty_sheaf`/`refill_sheaf`
//! (the alloc side). A unit must be dependency-closed to compile and
//! test. The resolution: c.2 = the sheaf layer + the alloc path + the
//! FREE CORE the alloc path calls; c.3 = the pcs-level free path
//! (`kmem_cache_free` entry + `slab_free`/`free_to_pcs`/
//! `can_free_to_pcs` + `__pcs_replace_full_main` +
//! `__pcs_install_empty_sheaf` + the flush family + the bulk-free
//! entries). The dependency order holds: c.3's install/replace call
//! c.2's `alloc_empty_sheaf`/`refill_sheaf`/barn; c.2's flush calls
//! only the free core (in c.2).
//!
//! The representation decisions (§3.13 point 8 + this session):
//!
//! - `SheafId: u32` — the sheaf pool slot. The sentinels:
//!   [`SHEAF_NONE`] (`u32::MAX` — the `spare`/`rcu_free`/
//!   `sheaf_partial` default; the baseline's NULL pointer) and
//!   [`SHEAF_BOOTSTRAP`] (`u32::MAX - 1` — the shared static
//!   zero-capacity bootstrap sheaf, slub.c:7805).
//! - The sheaf storage: [`SheafPool`] (`[Sheaf; SHEAF_POOL_CAP]`) —
//!   the pool slot ABSTRACTS the kmalloc'd sheaf memory (the charging
//!   path is the observable accounting — the buddy/slab consumption;
//!   the sheaf pointer is internal, never exposed to consumers —
//!   recorded). The `__GFP_ZERO` charging → the pool slot zero-init
//!   by construction (faithful).
//! - The barn lists: the array TAIL = the list HEAD (the baseline's
//!   `list_add` HEAD-insert + `list_first_entry`/`list_del` HEAD-take
//!   pair = LIFO discipline — the last put is the first get; recorded).
//! - The detached freelist (build_detached_freelist): the baseline
//!   builds the chain by writing next-pointers INTO the object memory
//!   (`set_freepointer`); the model materializes the chain as a
//!   take-order index sequence ([`DetachedFreelist`]) — the slab's
//!   index-space freelist reproduces the observable chain ORDER
//!   exactly (the §3.13 point 8 decision applied to the free side).
//! - The locks: the per-cache sheaf `CpuLock`s in
//!   [`SlubState::sheaf_locks`] ([`crate::lock`]) — the
//!   `local_trylock` fast paths decline on contention and the
//!   blocking form fails loud reentrant (single-threaded BSP; the
//!   `spin_lock` disciplines stay outcome-inert; recorded per site).
//! - `slab_nid` ≡ node 0 (single node — the memdesc nid recorded at
//!   the buddy allocation; the summary decision).
//! - The CPU: the BSP = cpu 0 (`this_cpu_ptr` — the slice is
//!   single-threaded; the per-CPU arrays carry all
//!   [`NR_POSSIBLE_CPUS`] entries for the init discipline, but the
//!   alloc path uses cpu 0 — recorded).
//!
//! Every item cites the frozen baseline (v7.3.9 `d88db0afbbce`).

use buddy::BuddyObjModel;

use crate::cache::{
    KmemCache, SIZEOF_VOID_P, SLAB_KMALLOC, SLAB_SHEAF_OBJECTS_OFFSET, SLAB_TYPESAFE_BY_RCU,
};
use crate::geometry::{fls, get_order, MAX_PAGE_ORDER, PAGE_SIZE};
use crate::gfp;
use crate::kmalloc::{
    size_index_elem, KmallocCacheType, KMALLOC_MAX_CACHE_SIZE, KMALLOC_SIZE_INDEX, NR_KMALLOC_TYPES,
};
use crate::slab::{
    alloc_flags_allow_spinning, alloc_from_new_slab, allocate_slab, object_address, object_index,
    CacheRegistry, LargeKmallocTable, NodeLists, SlabAlloc, SlabError, SlabVmstat, CACHE_CAP,
    MAX_OBJS_PER_SLAB, NUMA_NO_NODE, SLAB_ALLOC_DEFAULT,
};

// ---------------------------------------------------------------------------
// The constants.
// ---------------------------------------------------------------------------

/// `NR_POSSIBLE_CPUS` — the `for_each_possible_cpu` bound. The golden
/// profile: SMP 4 (`CPUs=4` — the SLUB banner target; the smp boot
/// enumeration). The payload re-verifies (the design §3.13 open
/// item). Fail-loud bound for the per-CPU sheaf arrays.
pub const NR_POSSIBLE_CPUS: usize = 4;

/// `SHEAF_CAP` — the per-sheaf object-array bound. The init profile's
/// max capacity = 60 (the `calculate_sheaf_capacity` bucket rounding —
/// the size < 256 caches → 60); the consumer geometries (M-B.13f)
/// RE-VERIFY it (the explicit `args->sheaf_capacity` requests could
/// exceed — fail-loud, no silent truncation).
pub const SHEAF_CAP: usize = 64;

/// `SHEAF_POOL_CAP` — the sheaf-pool capacity. The init profile: 156
/// bootstrap kmalloc sheafs + 8 bootstrap-cache sheafs (the c.4
/// `bootstrap_cache_sheaves`) + the transient replace-empty-main
/// allocations (bounded by the live sheafs — main+spare per cache).
/// The c.4 init chain RE-VERIFIES the high-water (recorded).
pub const SHEAF_POOL_CAP: usize = 320;

/// `MAX_FULL_SHEAVES` (slub.c:418 — 10).
pub const MAX_FULL_SHEAVES: usize = 10;
/// `MAX_EMPTY_SHEAVES` (slub.c:419 — 10).
pub const MAX_EMPTY_SHEAVES: usize = 10;

/// [`SHEAF_NONE`] — the "no sheaf" sentinel (the baseline's NULL
/// pointer — the `spare`/`rcu_free`/`sheaf_partial` default). Not a
/// pool slot (the pool alloc never returns it; the pool get fails loud
/// on it).
pub const SHEAF_NONE: u64 = u64::MAX;
/// [`SHEAF_BOOTSTRAP`] — the shared static bootstrap sheaf
/// (slub.c:7805 — `static struct slab_sheaf bootstrap_sheaf = {}`:
/// zero size, NULL cache, zero capacity; the capacity-0 caches'
/// `pcs->main`; never modified, never freed — the destroy path is out
/// of slice). Not a pool slot.
pub const SHEAF_BOOTSTRAP: u64 = u64::MAX - 1;

/// The (type, index) "not created" sentinel in the
/// [`KmallocSheafMaps`] (the c.4 init chain populates it; a charging
/// decode before population is a model violation — fail-loud).
pub const KMALLOC_CACHE_MISSING: u32 = u32::MAX;

/// `SLAB_ALLOC_NEW_SLAB` (slab.h:23 — 0x02; the
/// `alloc_slab_obj_exts` flag — the obj_exts path dead, SLAB_OBJ_EXT
/// unset).
pub const SLAB_ALLOC_NEW_SLAB: u32 = 0x02;
/// `SLAB_ALLOC_NO_RECURSE` (slab.h:24 — 0x04; the kmalloc-recursion
/// prevention — `__alloc_empty_sheaf` sets it for the SLAB_KMALLOC
/// caches; `alloc_empty_sheaf` guards on it).
pub const SLAB_ALLOC_NO_RECURSE: u32 = 0x04;
/// `SLAB_ALLOC_NO_OBJ_EXT` (slab.h:25 — 0x08; the obj_exts suppression
/// — dead, SLAB_OBJ_EXT unset; the `kmalloc_type` NO_OBJ_EXT branch
/// aliases NORMAL — recorded).
pub const SLAB_ALLOC_NO_OBJ_EXT: u32 = 0x08;

/// `GFP_RECLAIM_MASK` (mm/internal.h:146-149 —
/// `__GFP_RECLAIM | __GFP_HIGH | __GFP_IO | __GFP_FS | __GFP_NOWARN |
/// __GFP_RETRY_MAYFAIL | __GFP_NOFAIL | __GFP_NORETRY | __GFP_MEMALLOC
/// | __GFP_NOMEMALLOC | __GFP_NOLOCKDEP`; CONFIG_LOCKDEP unset →
/// `__GFP_NOLOCKDEP` = 0 — recorded). The `new_slab` mask half.
pub const GFP_RECLAIM_MASK: u32 = gfp::GFP_RECLAIM
    | gfp::GFP_HIGH
    | gfp::GFP_IO
    | gfp::GFP_FS
    | gfp::GFP_NOWARN
    | gfp::GFP_RETRY_MAYFAIL
    | gfp::GFP_NOFAIL
    | gfp::GFP_NORETRY
    | gfp::GFP_MEMALLOC
    | gfp::GFP_NOMEMALLOC;

/// `GFP_CONSTRAINT_MASK` (mm/internal.h:155 — `__GFP_HARDWALL |
/// __GFP_THISNODE`). The `new_slab` mask half.
pub const GFP_CONSTRAINT_MASK: u32 = gfp::GFP_HARDWALL | gfp::GFP_THISNODE;

/// `GFP_SLAB_BUG_MASK` (mm/internal.h:158 — `__GFP_DMA32 |
/// __GFP_HIGHMEM | ~__GFP_BITS_MASK`). The `new_slab` bug check — the
/// baseline fixes the flags up with a warning (kmalloc_fix_flags,
/// slab_common.c); the slice's callers never pass DMA32/HIGHMEM → the
/// model FAILS LOUD (a model violation if it fires — recorded).
pub const GFP_SLAB_BUG_MASK: u32 = gfp::GFP_DMA32 | gfp::GFP_HIGHMEM | !gfp::GFP_BITS_MASK;

/// `OBJCGS_CLEAR_MASK` (slub.c:2082-2085 — `__GFP_DMA |
/// __GFP_RECLAIMABLE | __GFP_ACCOUNT | __GFP_NOFAIL | __GFP_THISNODE |
/// __GFP_COMP`). The `alloc_empty_sheaf` gfp strip (the sheaf charging
/// never carries those bits — the kmalloc type decode therefore always
/// lands NORMAL for the sheaf charging; recorded).
pub const OBJCGS_CLEAR_MASK: u32 = gfp::GFP_DMA
    | gfp::GFP_RECLAIMABLE
    | gfp::GFP_ACCOUNT
    | gfp::GFP_NOFAIL
    | gfp::GFP_THISNODE
    | gfp::GFP_COMP;

/// `GFP_KERNEL` (gfp_types.h:371 — `__GFP_RECLAIM | __GFP_IO |
/// __GFP_FS` = 0xCC0). The init-chain charging gfp
/// (`init_percpu_sheaves`/`bootstrap_cache_sheaves`).
pub const GFP_KERNEL: u32 = gfp::GFP_RECLAIM | gfp::GFP_IO | gfp::GFP_FS;

/// `GFP_NOWAIT` (gfp_types.h:373 — `__GFP_KSWAPD_RECLAIM |
/// __GFP_NOWARN` = 0x2800). The `___slab_alloc` trynode composition.
pub const GFP_NOWAIT: u32 = gfp::GFP_KSWAPD_RECLAIM | gfp::GFP_NOWARN;

/// `numa_mem_id()`/`numa_node_id()` ≡ 0 (single node — the recorded
/// decision; the zonelist walk / the barn node / the partial node all
/// resolve to node 0).
pub const NUMA_MEM_ID: i32 = 0;

/// The BSP CPU index (`this_cpu_ptr` — the slice is single-threaded;
/// recorded).
pub const BSP_CPU: usize = 0;

/// The `refill_sheaf` failure sentinel (the baseline's -ENOMEM — the
/// errno VALUE is not tracked by the model; the caller tests != 0 —
/// recorded).
pub const REFILL_ENOMEM: i32 = -1;

// ---------------------------------------------------------------------------
// The slab_sheaf (slub.c:430-446).
// ---------------------------------------------------------------------------

/// `struct slab_sheaf` — the sheaf. The baseline layout: the union
/// (16 — `barn_list`/`rcu_head`/`llnode`/`{capacity, pfmemalloc}`) +
/// `cache` (8) + `size` (4) + `node` (4) = the 32-byte header
/// ([`SLAB_SHEAF_OBJECTS_OFFSET`]) + the flexible `objects[]` array.
/// The model: the pool slot ([`SheafPool`]) + the fields. The union's
/// `barn_list` linkage → the barn arrays ([`Barn`]); the
/// `{capacity, pfmemalloc}` prefilled member → out of slice (the
/// debug prefill path — recorded); `rcu_head`/`llnode` → the rcu
/// batching out of slice (`rcu_free` stays [`SHEAF_NONE`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheaf {
    /// The pool slot in use (the tombstone discipline — the [`Sheaf`]
    /// [`release`](SheafPool::release) frees the slot).
    pub allocated: bool,
    /// `sheaf->cache` — the cache id (the registry counterpart; the
    /// bootstrap sheaf's NULL cache → the sentinel, never a pool slot).
    pub cache_id: u32,
    /// The union's `capacity` member (the prefilled sheaf path — out
    /// of slice; kept for structural fidelity, set at alloc).
    pub capacity: u32,
    /// `sheaf->size` — the object count held.
    pub size: u32,
    /// `sheaf->node` — the rcu-sheaf node field (the rcu batching out
    /// of slice — stays 0; recorded).
    pub node: i32,
    /// The sheaf-MEMORY object address (the `__alloc_empty_sheaf`
    /// charging address — the kmalloc object the sheaf struct itself
    /// occupies). The frozen `free_empty_sheaf` does `kfree(sheaf)` →
    /// the object returns to its source cache's sheaf (free_to_pcs);
    /// the model tracks it here so the release models the return
    /// (the d.3a-trace-2 kmalloc-128 mismatch fix — design §3.14 (xi)).
    pub charged_obj: u64,
    /// The sheaf-memory object's SOURCE cache id (the `sheaf_size`
    /// decode — the kmalloc bucket the charging landed in; the
    /// `free_empty_sheaf` kfree target).
    pub mem_cache_id: u32,
    /// `sheaf->objects[]` — the object addresses (the model's u64
    /// byte-address identity — §3.13 point 8).
    pub objects: [u64; SHEAF_CAP],
}

/// An allocated object and the cache that owns it.
///
/// Large kmalloc allocations use [`KMALLOC_CACHE_MISSING`] because their
/// release goes through `large::kfree` rather than a slab-cache free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChargedObject {
    pub addr: u64,
    pub cache_id: u32,
}

/// The stage of a `krealloc` operation whose caller-visible result could not
/// be completed without losing an object identity.
///
/// This is model-only ownership metadata, not a Linux `task_struct` or slab
/// field. `Cleanup` means the old object is still owned by the caller and the
/// replacement still needs release. `OldFreeStarted` means the old-free call
/// was entered after a successful copy; a later error may already have
/// transferred or partially released the old object, so a blind retry is not
/// permitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KreallocPendingStage {
    Cleanup { started: bool },
    OldFreeStarted,
}

/// Both identities and both errors for an unresolved `krealloc` transition.
/// The original error is retained while a replacement-cleanup error is being
/// retried. The record is cleared only after the corresponding ownership
/// transition completes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KreallocPending {
    pub old: u64,
    pub replacement: u64,
    pub new_size: u32,
    pub gfp: u32,
    pub stage: KreallocPendingStage,
    pub original_error: SlabError,
    pub cleanup_error: Option<SlabError>,
}

impl Sheaf {
    /// The zeroed sheaf (the `__GFP_ZERO` charging → zero by
    /// construction; the pool release re-zeroes — the model hygiene,
    /// recorded).
    pub const ZERO: Sheaf = Sheaf {
        allocated: false,
        cache_id: 0,
        capacity: 0,
        size: 0,
        node: 0,
        charged_obj: 0,
        mem_cache_id: 0,
        objects: [0; SHEAF_CAP],
    };

    fn overflow_object_address(&self, index: usize) -> Result<u64, SlabError> {
        if self.charged_obj == 0 {
            return Err(SlabError::BackingOutOfRange(0, SIZEOF_VOID_P as usize));
        }
        let offset = (index as u64)
            .checked_mul(SIZEOF_VOID_P as u64)
            .and_then(|value| (SLAB_SHEAF_OBJECTS_OFFSET as u64).checked_add(value))
            .ok_or(SlabError::BackingOutOfRange(
                self.charged_obj,
                SIZEOF_VOID_P as usize,
            ))?;
        self.charged_obj
            .checked_add(offset)
            .ok_or(SlabError::BackingOutOfRange(
                self.charged_obj,
                SIZEOF_VOID_P as usize,
            ))
    }

    /// Read one object address without going beyond the normal inline array.
    /// Oversize entries live in the charged sheaf-memory object's flexible
    /// array, so their extent is checked by `slabmem` on every access.
    pub fn object_at(&self, model: &BuddyObjModel<'_>, index: usize) -> Result<u64, SlabError> {
        if index >= self.capacity as usize {
            return Err(SlabError::ObjectIndexOutOfRange(index as u32));
        }
        if index < SHEAF_CAP {
            return Ok(self.objects[index]);
        }
        let address = self.overflow_object_address(index)?;
        let mut bytes = [0u8; 8];
        crate::slabmem::read_into(model, address, &mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    /// Write one object address, preserving the normal inline representation
    /// and using checked charged backing only for the oversize suffix.
    pub fn set_object_at(
        &mut self,
        model: &mut BuddyObjModel<'_>,
        index: usize,
        value: u64,
    ) -> Result<(), SlabError> {
        if index >= self.capacity as usize {
            return Err(SlabError::ObjectIndexOutOfRange(index as u32));
        }
        if index < SHEAF_CAP {
            self.objects[index] = value;
            return Ok(());
        }
        let address = self.overflow_object_address(index)?;
        crate::slabmem::write_bytes(model, address, &value.to_le_bytes())
    }
}

// ---------------------------------------------------------------------------
// The sheaf pool.
// ---------------------------------------------------------------------------

/// The sheaf pool — `[Sheaf; SHEAF_POOL_CAP]` (the slot abstraction of
/// the kmalloc'd sheaf memory — recorded above). Fail-loud: the
/// capacity bound ([`SHEAF_CAP`]), the pool overflow, the stale/sentinel
/// id.
#[derive(Debug)]
pub struct SheafPool {
    sheafs: [Sheaf; SHEAF_POOL_CAP],
    /// The high-water mark (the slot discipline — the released slots
    /// are reused).
    count: usize,
}

impl SheafPool {
    /// The empty pool.
    pub const fn new() -> Self {
        Self {
            sheafs: [Sheaf::ZERO; SHEAF_POOL_CAP],
            count: 0,
        }
    }
}

impl Default for SheafPool {
    fn default() -> Self {
        Self::new()
    }
}

impl SheafPool {
    /// The allocated-slot count.
    pub fn len(&self) -> usize {
        self.sheafs.iter().filter(|s| s.allocated).count()
    }

    /// Whether the pool holds no allocated slots.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The pool slot allocation (the `__alloc_empty_sheaf` charging
    /// side — the model-internal bookkeeping; the charging path is the
    /// observable accounting). Fail-loud: the capacity bound, the pool
    /// overflow.
    pub fn alloc(&mut self, cache_id: u32, capacity: u32) -> Result<u64, SlabError> {
        if capacity > SHEAF_CAP as u32 {
            return Err(SlabError::SheafCapacityTooLarge(capacity));
        }
        self.alloc_slot(cache_id, capacity)
    }

    fn alloc_slot(&mut self, cache_id: u32, capacity: u32) -> Result<u64, SlabError> {
        for id in 0..SHEAF_POOL_CAP {
            if !self.sheafs[id].allocated {
                self.sheafs[id] = Sheaf {
                    allocated: true,
                    cache_id,
                    capacity,
                    size: 0,
                    node: 0,
                    charged_obj: 0,
                    mem_cache_id: 0,
                    objects: [0; SHEAF_CAP],
                };
                if id >= self.count {
                    self.count = id + 1;
                }
                return Ok(id as u64);
            }
        }
        Err(SlabError::SheafPoolOverflow)
    }

    pub(crate) fn alloc_oversize(
        &mut self,
        cache_id: u32,
        capacity: u32,
    ) -> Result<u64, SlabError> {
        if capacity <= SHEAF_CAP as u32 {
            return Err(SlabError::SheafCapacityTooLarge(capacity));
        }
        self.alloc_slot(cache_id, capacity)
    }

    /// Resolve either an inline pool ID or a charged sheaf-memory address.
    /// Production dynamic per-CPU areas carry the latter; host-model areas
    /// retain the former.  Address lookup is done before slot lookup so a
    /// small model ID can never be confused with a live charged object.
    fn resolve(&self, id: u64) -> Result<usize, SlabError> {
        for (index, sheaf) in self.sheafs.iter().enumerate() {
            if sheaf.allocated && id != 0 && sheaf.charged_obj == id {
                return Ok(index);
            }
        }
        if id < SHEAF_POOL_CAP as u64 && self.sheafs[id as usize].allocated {
            return Ok(id as usize);
        }
        Err(SlabError::SheafIdInvalid(id))
    }

    /// The slot get — fail-loud on the sentinels / out-of-range /
    /// released (the stale-id guard).
    pub fn get<I: Into<u64>>(&self, id: I) -> Result<&Sheaf, SlabError> {
        let index = self.resolve(id.into())?;
        Ok(&self.sheafs[index])
    }

    /// The slot get_mut (the same fail-loud discipline).
    pub fn get_mut<I: Into<u64>>(&mut self, id: I) -> Result<&mut Sheaf, SlabError> {
        let index = self.resolve(id.into())?;
        Ok(&mut self.sheafs[index])
    }

    /// The slot release (the `kfree` counterpart — the baseline does
    /// not zero on free; the model re-zeroes for determinism — the
    /// next alloc zero-inits anyway; recorded).
    pub fn release<I: Into<u64>>(&mut self, id: I) -> Result<(), SlabError> {
        let sheaf = self.get_mut(id)?;
        *sheaf = Sheaf::ZERO;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// The per-CPU sheaves (slub.c:448-453) + the cache sheaf state.
// ---------------------------------------------------------------------------

/// `struct slub_percpu_sheaves` — the per-CPU sheaf state.
///
/// The lock word and its padding are followed by three pointer-sized slots.
/// The model keeps the lock in [`SlubState::sheaf_locks`] (the BSP CPU is the
/// only holder — recorded), while the pointer slots use the existing sheaf
/// identity representation.  Dynamic production areas store the charged
/// sheaf address in those slots; inline host-model areas store its pool ID.
/// Both representations are pointer-sized and have the pinned C offsets.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PerCpuSheaves {
    /// `local_trylock_t lock` (the model's separate lock remains authoritative).
    pub lock: u32,
    _lock_padding: u32,
    /// `pcs->main` — a sheaf address or model ID, or [`SHEAF_NONE`].
    pub main: u64,
    /// `pcs->spare` — a sheaf address or model ID, or [`SHEAF_NONE`].
    pub spare: u64,
    /// `pcs->rcu_free` — a sheaf address or model ID, or [`SHEAF_NONE`].
    pub rcu_free: u64,
}

impl PerCpuSheaves {
    /// The uninitialized state (the `alloc_percpu` zero-init counterpart;
    /// the baseline's NULL pointers are represented by the sentinels).
    pub const ZERO: PerCpuSheaves = PerCpuSheaves {
        lock: 0,
        _lock_padding: 0,
        main: SHEAF_NONE,
        spare: SHEAF_NONE,
        rcu_free: SHEAF_NONE,
    };
}

const _: () = assert!(core::mem::size_of::<PerCpuSheaves>() == 32);
const _: () = assert!(core::mem::align_of::<PerCpuSheaves>() == 8);
const _: () = assert!(core::mem::offset_of!(PerCpuSheaves, main) == 8);
const _: () = assert!(core::mem::offset_of!(PerCpuSheaves, spare) == 16);
const _: () = assert!(core::mem::offset_of!(PerCpuSheaves, rcu_free) == 24);

/// The per-cache sheaf state — the `s->cpu_sheaves` per-CPU area
/// (`alloc_percpu(struct slub_percpu_sheaves)` — all
/// [`NR_POSSIBLE_CPUS`] entries; the alloc path uses [`BSP_CPU`]).
///
/// The array is not copyable: a dynamic area has one owner and is moved
/// during bootstrap or released during creation rollback.
#[derive(Debug)]
pub struct CacheSheaves {
    /// The per-CPU sheaf states, backed by either inline model storage or a
    /// live dynamic per-CPU area.
    pub percpu: percpu::PerCpuArray<PerCpuSheaves, NR_POSSIBLE_CPUS>,
}

impl CacheSheaves {
    /// The uninitialized state.
    pub const ZERO: CacheSheaves = CacheSheaves {
        percpu: percpu::PerCpuArray::new([PerCpuSheaves::ZERO; NR_POSSIBLE_CPUS]),
    };
}

impl Default for CacheSheaves {
    fn default() -> Self {
        Self::ZERO
    }
}

// ---------------------------------------------------------------------------
// The node_barn (slub.c:421-428).
// ---------------------------------------------------------------------------

/// `struct node_barn` — the per-node sheaf barn. The baseline: the
/// lock + the `sheaves_full`/`sheaves_empty` lists + `sheaf_partial` +
/// the `nr_full`/`nr_empty` counters. The model: the arrays (the array
/// TAIL = the list HEAD — the LIFO discipline recorded above; the
/// counters = the lengths) + the `allocated` flag (the baseline's
/// `s->per_node[node].barn` pointer — NULL until the c.4 bootstrap
/// allocates it; the `__pcs_replace_empty_main` backs off on it).
/// `sheaf_partial` → the c.3 flush family (stays [`SHEAF_NONE`]).
#[derive(Debug)]
pub struct Barn {
    /// The barn allocated (the c.4 `bootstrap_cache_sheaves`/
    /// `bootstrap_kmalloc_sheaves` set it — the kmalloc'd
    /// `sizeof(node_barn)` = 56 → kmalloc-64).
    pub allocated: bool,
    full: [u64; MAX_FULL_SHEAVES],
    full_len: usize,
    empty: [u64; MAX_EMPTY_SHEAVES],
    empty_len: usize,
    /// `barn->sheaf_partial` (the c.3 flush family — stays
    /// [`SHEAF_NONE`]).
    pub sheaf_partial: u64,
    /// `barn->lock` (slub.c:3152 — `spin_lock_irqsave`): every list
    /// operation below acquires/releases it (the NodeLists
    /// `list_lock` pattern). The `allow_spin` callers take the
    /// trylock and DECLINE when it is held — the atomic-context
    /// retry semantics the smp pins exercise.
    pub lock: crate::lock::CpuLock,
    /// The interrupt state `spin_lock_irqsave` saves/restores.
    pub irq_enabled: bool,
    /// Preemption depth while `lock` is held.
    pub preempt_depth: u32,
}

impl Barn {
    /// The empty barn (the `barn_init` counterpart — slub.c:3296-3304,
    /// including the `spin_lock_init`).
    pub const fn new() -> Self {
        Self {
            allocated: false,
            full: [SHEAF_NONE; MAX_FULL_SHEAVES],
            full_len: 0,
            empty: [SHEAF_NONE; MAX_EMPTY_SHEAVES],
            empty_len: 0,
            sheaf_partial: SHEAF_NONE,
            lock: crate::lock::CpuLock::new(),
            irq_enabled: true,
            preempt_depth: 0,
        }
    }
}

impl Default for Barn {
    fn default() -> Self {
        Self::new()
    }
}

impl Barn {
    /// `barn->nr_full` (the racy reads — single-threaded: the length).
    pub fn nr_full(&self) -> usize {
        self.full_len
    }

    /// `barn->nr_empty` (the racy reads — single-threaded: the length).
    pub fn nr_empty(&self) -> usize {
        self.empty_len
    }

    /// `spin_lock_irqsave(&barn->lock, flags)`: acquire the barn lock,
    /// disabling interrupts; returns the saved state. Fails loud if
    /// already held (a spinlock would deadlock — the NodeLists
    /// `list_lock` convention).
    pub fn lock_irqsave(&mut self) -> Result<bool, SlabError> {
        if self.lock.busy() {
            return Err(SlabError::LocalLockContended);
        }
        crate::lock::checked_preempt_increment(&mut self.preempt_depth)?;
        self.lock.held = true;
        let saved = self.irq_enabled;
        self.irq_enabled = false;
        Ok(saved)
    }

    /// `spin_trylock_irqsave(&barn->lock, flags)`: acquire without
    /// blocking; `None` = declined (the baseline's
    /// `else if (!spin_trylock_irqsave(...))` decline — NULL /
    /// `-EBUSY`).
    pub fn trylock_irqsave(&mut self) -> Option<bool> {
        if self.lock.busy() {
            return None;
        }
        if crate::lock::checked_preempt_increment(&mut self.preempt_depth).is_err() {
            return None;
        }
        self.lock.held = true;
        let saved = self.irq_enabled;
        self.irq_enabled = false;
        Some(saved)
    }

    /// `spin_unlock_irqrestore(&barn->lock, flags)`.
    pub fn unlock_irqrestore(&mut self, saved_enabled: bool) -> Result<(), SlabError> {
        if !self.lock.held {
            return Err(SlabError::LocalUnlockUnheld);
        }
        self.lock.held = false;
        self.preempt_depth = self.preempt_depth.saturating_sub(1);
        self.irq_enabled = saved_enabled;
        Ok(())
    }

    /// The list HEAD push (the `list_add` counterpart — the array
    /// tail append; the fail-loud bound is the model's slice discipline
    /// — the baseline ignores the limits on the put paths: "Breaching
    /// the barn's sheaf limits ... just ignore them" — recorded).
    fn push_head(&mut self, full: bool, id: u64) -> Result<(), SlabError> {
        if full {
            if self.full_len >= MAX_FULL_SHEAVES {
                return Err(SlabError::BarnOverflow);
            }
            self.full[self.full_len] = id;
            self.full_len += 1;
        } else {
            if self.empty_len >= MAX_EMPTY_SHEAVES {
                return Err(SlabError::BarnOverflow);
            }
            self.empty[self.empty_len] = id;
            self.empty_len += 1;
        }
        Ok(())
    }

    /// The list HEAD take (the `list_first_entry` + `list_del`
    /// counterpart — the array tail pop).
    fn pop_head(&mut self, full: bool) -> Option<u64> {
        if full {
            if self.full_len == 0 {
                return None;
            }
            self.full_len -= 1;
            Some(self.full[self.full_len])
        } else {
            if self.empty_len == 0 {
                return None;
            }
            self.empty_len -= 1;
            Some(self.empty[self.empty_len])
        }
    }

    /// `list_splice_init` of both barn lists (slub.c:3316-3330 — the
    /// `barn_shrink` detach under `barn->lock`): drain the full and
    /// empty lists in HEAD order and reset the counts. Returns
    /// `(full, empty)` sheaf ids.
    pub fn take_all(
        &mut self,
    ) -> Result<
        (
            [u64; MAX_FULL_SHEAVES],
            usize,
            [u64; MAX_EMPTY_SHEAVES],
            usize,
        ),
        SlabError,
    > {
        let saved = self.lock_irqsave()?;
        let mut full = [SHEAF_NONE; MAX_FULL_SHEAVES];
        let mut empty = [SHEAF_NONE; MAX_EMPTY_SHEAVES];
        full[..self.full_len].copy_from_slice(&self.full[..self.full_len]);
        empty[..self.empty_len].copy_from_slice(&self.empty[..self.empty_len]);
        let counts = (self.full_len, self.empty_len);
        self.full_len = 0;
        self.empty_len = 0;
        self.unlock_irqrestore(saved)?;
        Ok((full, counts.0, empty, counts.1))
    }

    /// `barn_get_empty_sheaf(barn, allow_spin)` (slub.c:3142-3172 — the
    /// `nr_empty` racy gate, the `allow_spin` lock/trylock split and
    /// the DECLINE (`None` — another CPU holds the lock in atomic
    /// context; the caller's BARN_GET_FAIL / alloc_empty branch), the
    /// locked recheck + the HEAD take).
    pub fn get_empty_sheaf(&mut self, allow_spin: bool) -> Result<Option<u64>, SlabError> {
        // The racy gate (`data_race(barn->nr_empty)`).
        if self.empty_len == 0 {
            return Ok(None);
        }
        let saved = if allow_spin {
            self.lock_irqsave()?
        } else {
            match self.trylock_irqsave() {
                Some(saved) => saved,
                None => return Ok(None), // the decline
            }
        };
        // The locked recheck (`if (likely(barn->nr_empty))`).
        let taken = self.pop_head(false);
        self.unlock_irqrestore(saved)?;
        Ok(taken)
    }

    /// `barn_put_empty_sheaf(barn, sheaf)` (slub.c:3174-3184 — the
    /// blocking lock + the HEAD push; "We ignore the limit on empty
    /// sheaves as the number of sheaves doesn't change" — the model's
    /// array bound fails loud instead; recorded).
    pub fn put_empty_sheaf(&mut self, id: u64) -> Result<(), SlabError> {
        let saved = self.lock_irqsave()?;
        let pushed = self.push_head(false, id);
        self.unlock_irqrestore(saved)?;
        pushed
    }

    /// `barn_put_full_sheaf(barn, sheaf)` (slub.c:3186-3196 — the
    /// blocking lock + the HEAD push).
    pub fn put_full_sheaf(&mut self, id: u64) -> Result<(), SlabError> {
        let saved = self.lock_irqsave()?;
        let pushed = self.push_head(true, id);
        self.unlock_irqrestore(saved)?;
        pushed
    }

    /// `barn_replace_empty_sheaf(barn, empty, allow_spin)`
    /// (slub.c:3230-3256 — the `nr_full` racy gate, the `allow_spin`
    /// lock/trylock split and the DECLINE (`None`, like a missing full
    /// sheaf — the caller's BARN_GET_FAIL branch), the locked HEAD
    /// full take + the empty HEAD push + the counter exchange).
    pub fn replace_empty_sheaf(
        &mut self,
        empty: u64,
        allow_spin: bool,
    ) -> Result<Option<u64>, SlabError> {
        // The racy gate (`data_race(barn->nr_full)`).
        if self.full_len == 0 {
            return Ok(None);
        }
        let saved = if allow_spin {
            self.lock_irqsave()?
        } else {
            match self.trylock_irqsave() {
                Some(saved) => saved,
                None => return Ok(None), // the decline
            }
        };
        // The locked recheck (`if (likely(barn->nr_full))`).
        let mut result = Ok(None);
        if let Some(full) = self.pop_head(true) {
            result = self.push_head(false, empty).map(|()| Some(full));
        }
        self.unlock_irqrestore(saved)?;
        result
    }

    /// `barn_replace_full_sheaf(barn, full, allow_spin)` (slub.c:
    /// 3259-3295 — M-B.13c.3) — "If a full sheaf is available, return
    /// it and put the supplied full one to barn" — the reverse
    /// exchange of [`replace_empty_sheaf`](Self::replace_empty_sheaf).
    ///
    /// The baseline flow (cited): the racy gates — `nr_full >=
    /// MAX_FULL_SHEAVES` → `-E2BIG` ("we don't repeat this check under
    /// barn->lock as it's not critical"); `!nr_empty` → `-ENOMEM`; the
    /// `allow_spin` lock/trylock split — the trylock failure →
    /// `ERR_PTR(-EBUSY)` (:3277-3279); the locked recheck `nr_empty` →
    /// the HEAD empty take + the full HEAD push + the counter
    /// exchange; the recheck failure → `-ENOMEM` (dead
    /// single-threaded).
    ///
    /// The model: the result enum ([`BarnReplaceResult`]) — the errno
    /// values mapped to the variants (the errno discipline recorded at
    /// [`REFILL_ENOMEM`]).
    pub fn replace_full_sheaf(
        &mut self,
        full: u64,
        allow_spin: bool,
    ) -> Result<BarnReplaceResult, SlabError> {
        // The racy gates (single-threaded — the values stable).
        if self.full_len >= MAX_FULL_SHEAVES {
            return Ok(BarnReplaceResult::E2Big);
        }
        if self.empty_len == 0 {
            return Ok(BarnReplaceResult::Enomem);
        }
        let saved = if allow_spin {
            self.lock_irqsave()?
        } else {
            match self.trylock_irqsave() {
                Some(saved) => saved,
                // `ERR_PTR(-EBUSY)` (:3279).
                None => return Ok(BarnReplaceResult::Ebusy),
            }
        };
        // The locked recheck (single-threaded: the values unchanged —
        //  the recheck-failure branch dead, recorded).
        if self.empty_len == 0 {
            self.unlock_irqrestore(saved)?;
            return Ok(BarnReplaceResult::Enomem);
        }
        let result = match self.pop_head(false) {
            Some(empty) => self
                // The full push (the gate guarantees the capacity — the
                //  model bound: fail-loud on the violation).
                .push_head(true, full)
                .map(|()| BarnReplaceResult::Empty(empty)),
            None => Ok(BarnReplaceResult::Enomem),
        };
        self.unlock_irqrestore(saved)?;
        result
    }
}

/// `barn_replace_full_sheaf`'s result — the baseline's
/// `ERR_PTR(-E2BIG)` / `ERR_PTR(-ENOMEM)` / the empty sheaf pointer
/// mapped to the enum (the errno-value discipline recorded at
/// [`REFILL_ENOMEM`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarnReplaceResult {
    /// The empty sheaf (the exchange succeeded).
    Empty(u64),
    /// `-E2BIG` — the barn full list at [`MAX_FULL_SHEAVES`].
    E2Big,
    /// `-ENOMEM` — the barn empty list empty.
    Enomem,
    /// `-EBUSY` — the `!allow_spin` trylock decline (slub.c:3279 —
    /// another CPU holds `barn->lock`; the `__pcs_replace_full_main`
    /// caller treats it exactly like `-ENOMEM` → the alloc_empty
    /// fall-through).
    Ebusy,
}

// ---------------------------------------------------------------------------
// The kmalloc charging decode (kmalloc_slab / kmalloc_type).
// ---------------------------------------------------------------------------

/// The kmalloc cache map — `[type][index]` → cache_id. The c.4 init
/// chain (`create_kmalloc_caches`) populates it (the registry ids);
/// the charging decode reads it. Fail-loud on the missing entry (the
/// decode before population = a model violation).
#[derive(Clone, Copy, Debug)]
pub struct KmallocSheafMaps {
    /// The `[KmallocCacheType][index]` → cache_id map (the index bound
    /// = the [`KMALLOC_SIZE_INDEX`]/`KMALLOC_INFO_SIZE` 14-slot layout;
    /// [`KMALLOC_CACHE_MISSING`] = not created).
    pub caches: [[u32; 14]; NR_KMALLOC_TYPES],
}

impl KmallocSheafMaps {
    /// The empty map (all missing).
    pub const fn new() -> Self {
        Self {
            caches: [[KMALLOC_CACHE_MISSING; 14]; NR_KMALLOC_TYPES],
        }
    }
}

impl Default for KmallocSheafMaps {
    fn default() -> Self {
        Self::new()
    }
}

/// `kmalloc_type(flags, token)` (include/linux/slab.h:753-785 — the
/// reference-config decode). The baseline: the fast path
/// `(flags & KMALLOC_NOT_NORMAL_BITS) == 0` → `KMALLOC_NORMAL`; else
/// the priorities: 1) `__GFP_DMA` (ZONE_DMA=y) → `KMALLOC_DMA`;
/// 2) `!MEMCG || __GFP_RECLAIMABLE` → `KMALLOC_RECLAIM` (MEMCG unset →
/// the `!MEMCG` short-circuit — only RECLAIMABLE routes here); else
/// `KMALLOC_CGROUP` (aliases NORMAL — unreachable with MEMCG off). The
/// `KMALLOC_NOT_NORMAL_BITS` = `__GFP_RECLAIMABLE | __GFP_DMA` (MEMCG
/// off → no ACCOUNT — slab.h:748-751). The NO_OBJ_EXT branch
/// (`alloc_flags & SLAB_ALLOC_NO_OBJ_EXT` → KMALLOC_NO_OBJ_EXT):
/// SLAB_OBJ_EXT unset → the enumerator aliases NORMAL → no effect
/// (recorded). The token: KMALLOC_PARTITION_CACHES unset → unused
/// (recorded).
pub const fn kmalloc_type_decode(gfp: u32) -> KmallocCacheType {
    if gfp & gfp::GFP_DMA != 0 {
        KmallocCacheType::Dma
    } else if gfp & gfp::GFP_RECLAIMABLE != 0 {
        KmallocCacheType::Reclaim
    } else {
        KmallocCacheType::Normal
    }
}

/// `kmalloc_slab`'s index decode (mm/slab.h:431-449 — `size <= 192` →
/// `kmalloc_size_index[size_index_elem(size)]`; else `fls(size - 1)`).
pub const fn kmalloc_index_decode(size: u32) -> u32 {
    if size <= 192 {
        KMALLOC_SIZE_INDEX[size_index_elem(size) as usize] as u32
    } else {
        fls(size - 1)
    }
}

// ---------------------------------------------------------------------------
// The slab_alloc_context (slub.c:221-228).
// ---------------------------------------------------------------------------

/// `struct slab_alloc_context` — the scoped fields. The
/// `caller_addr` (the trace/set_track consumers — dead: SLUB_STATS +
/// SLAB_STORE_USER off) and the `lru` (the `kmem_cache_alloc_lru`
/// consumer — out of slice) are recorded out of scope.
#[derive(Clone, Copy, Debug)]
pub struct SlabAllocContext {
    /// `ac->orig_size` — the REQUESTED size (the kmalloc charging
    /// passes the request; `kmem_cache_alloc` passes `s->object_size`).
    /// Observably inert in the slice's flow (the `slub_debug_orig_size`
    /// zero-size narrowing false; kfence dead) — modeled faithfully.
    pub orig_size: u32,
    /// `ac->alloc_flags` — the [`SLAB_ALLOC_*`] flags.
    pub alloc_flags: u32,
}

// ---------------------------------------------------------------------------
// The SlubState (the c.2 umbrella).
// ---------------------------------------------------------------------------

/// Transient ownership recorded while a cache is being created.
///
/// This is rollback metadata, not another cache store. Each field is cleared
/// as its corresponding release completes so a cleanup retry cannot free the
/// same object twice.
#[derive(Clone, Copy, Debug, Default)]
pub struct CreationRollback {
    pub descriptor: Option<ChargedObject>,
    pub node: Option<ChargedObject>,
    pub barn: Option<ChargedObject>,
    pub registry_removed: bool,
}

/// Production per-CPU allocation callback types.
pub type PerCpuAllocFn =
    fn(usize, u64, u64, bool, u32) -> Result<Option<percpu::PerCpuArea>, SlabError>;
pub type PerCpuFreeFn = fn(usize, &percpu::PerCpuArea) -> Result<(), SlabError>;

/// The production per-CPU allocation backend.  The payload supplies the
/// live first-chunk borrower; host-model tests may leave it unset to retain
/// the inline model.  Allocation returns an owned area descriptor.  Free
/// borrows it so the owner retains it on error and drops it only after success.
#[derive(Clone, Copy)]
pub struct PerCpuAllocBackend {
    pub context: usize,
    pub alloc: PerCpuAllocFn,
    pub free: PerCpuFreeFn,
}

impl core::fmt::Debug for PerCpuAllocBackend {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PerCpuAllocBackend")
            .field("context", &self.context)
            .finish_non_exhaustive()
    }
}

/// The c.2 umbrella state — the allocation-path working set: the c.1
/// core (the registry + the vmstat) + the sheaf layer (the pool + the
/// per-cache node lists/barns/sheaves parallel to the registry ids) +
/// the kmalloc map + the init-window `gfp_allowed_mask`. The slab
/// metadata lives in the buddy memmap records (B4a —
/// [`crate::slabmem`]); the state carries no slab table.
///
/// The per-cache organization (the §3.13 refinement — the node partial
/// lists are PER-CACHE: `s->per_node[node].node` — each cache allocates
/// its own `kmem_cache_node` struct; the c.1 [`NodeLists`] is the
/// parameterized model, the umbrella organizes per-cache): the arrays
/// indexed by cache_id. The node STRUCT allocation itself
/// (`early_kmem_cache_node_alloc`/`init_kmem_cache_nodes`) is the c.4
/// init-chain wiring (recorded refinement).
#[derive(Debug)]
pub struct SlubState {
    /// The cache registry (c.1).
    pub registry: CacheRegistry,
    /// Transient descriptor/node/barn ownership for creation rollback.
    pub(crate) creation_rollback: [Option<CreationRollback>; CACHE_CAP],
    /// A descriptor whose registry insertion failed but whose cleanup has not
    /// completed.  This is model-only ownership metadata, not a C ABI field.
    /// It is retained only for pre-mutation cleanup failures so a later caller
    /// can repair and retry without losing the object identity.
    pub(crate) pending_descriptor: Option<ChargedObject>,
    /// Serialized creation must finish releasing the newest cache before
    /// inserting another descriptor. Keep rejected storage untyped.
    pub(crate) pending_percpu: Option<(u32, percpu::PerCpuArea, SlabError)>,
    /// A `krealloc` replacement or old-free transition whose ownership could
    /// not be completed. This is transient model metadata, never a cache store.
    pub(crate) pending_krealloc: Option<KreallocPending>,
    /// The slab vmstat (c.1).
    pub vmstat: SlabVmstat,
    /// The `__SetPageLargeKmalloc` page-state table (the M-B.19b
    /// large-kmalloc path — slub.c:5443; the kfree/`__ksize`
    /// back-off consumers out of slice — the mechanism lands here).
    pub large_kmalloc: LargeKmallocTable,
    /// The sheaf pool.
    pub sheaf_pool: SheafPool,
    /// The kmalloc cache map (the c.4 population).
    pub kmalloc_maps: KmallocSheafMaps,
    /// The `gfp_allowed_mask` — [`gfp::GFP_ALLOWED_MASK_BOOT`] during
    /// the slice's init window (the `kernel_init_freeable` opening is
    /// AFTER the slab init — gfp.rs recorded).
    pub gfp_allowed_mask: u32,
    /// The per-cache node partial lists (the `kmem_cache_node` state).
    pub node_lists: [NodeLists; CACHE_CAP],
    /// The per-cache barns (the `s->per_node[node].barn` counterparts).
    pub barns: [Barn; CACHE_CAP],
    /// The per-cache sheaf states (the `s->cpu_sheaves` counterparts).
    pub cache_sheaves: [CacheSheaves; CACHE_CAP],
    /// Optional production dynamic per-CPU allocator.  `None` is the
    /// host-model inline representation, not a production allocation fallback.
    pub percpu_alloc: Option<PerCpuAllocBackend>,
    /// The per-cache, per-CPU sheaf locks (the `s->cpu_sheaves->lock`
    /// members — the `local_*` macros resolve the CURRENT cpu, so the
    /// lock identity is per-(cache,cpu), not per-cache).
    pub sheaf_locks: [[crate::lock::CpuLock; NR_POSSIBLE_CPUS]; CACHE_CAP],
    /// The per-CPU interrupt/preemption state the locks manipulate
    /// (`local_*` act on the CURRENT cpu's accounting).
    pub cpus: [crate::lock::CpuState; NR_POSSIBLE_CPUS],
    /// The CURRENT cpu (the `get_cpu`/migration context the frozen
    /// `this_cpu_ptr` resolves against). Production runs single-CPU
    /// at boot (BSP_CPU); the smp differential corpus switches it
    /// (the T record) to exercise the per-cpu sheaf identity.
    pub current_cpu: usize,
    /// The original callback error when a scoped CPU migration could not
    /// restore the previous CPU because the callback left ownership behind.
    /// Wrapper state for failure observation, not a C per-CPU field.
    pub(crate) restore_error: core::cell::Cell<Option<SlabError>>,
    /// The deferred RCU callback queue for CPU0.  Secondary possible CPUs
    /// have independent queues in `rcu_secondary`; `rcu()` selects the queue
    /// for `current_cpu`, so CPU0 fixtures retain their existing view.
    pub rcu: crate::rcu::RcuQueue,
    /// Deferred RCU callback queues for possible CPUs 1 through 3.
    pub rcu_secondary: [crate::rcu::RcuQueue; NR_POSSIBLE_CPUS - 1],
    /// Indexed barrier-head records used when a token is linked outside an
    /// inline queue.  These are safe handles, not raw callback pointers.
    pub rcu_barriers: [crate::rcu::RcuBarrierNode; crate::rcu::RCU_BARRIER_CAP],
    /// Identifier allocated for the next SLUB barrier ordering token.
    pub(crate) next_rcu_barrier_id: u64,
    /// The ONLINE cpu set (the pin's `for_each_online_cpu` domain).
    /// The serialized [`crate::cpuhp::cpuhp_offline`] transition owns
    /// changes to this mask; the raw SLUB teardown callback does not.
    /// The differential corpus scripts it like
    /// [`SlubState::current_cpu`]: boot = all possible cpus online.  The
    /// shared `D <cpu>` mirror record clears the bit after the raw callback;
    /// the distinct `h <cpu>` record clears it before registered dispatch.
    /// The flush/shrink drivers iterate this set;
    /// `deferred_work_barrier` iterates every POSSIBLE cpu.
    pub cpu_online: [bool; NR_POSSIBLE_CPUS],
    /// The `DEFINE_PER_CPU(struct slub_flush_work, slub_flush)`
    /// (slub.c:521): the per-cpu flush work slot — the pin's
    /// `slub_flush_work` (slub.c:514-517). `skip` carries the
    /// `flush_all_cpus_locked` `has_pcs_used` decision beyond the
    /// driver's return (the corpus's drain witness).
    pub slub_flush: [crate::flush::SlubFlushWorkSlot; NR_POSSIBLE_CPUS],
    /// The `DEFINE_PER_CPU deferred_percpu_work` (slub.c:4123-4127):
    /// one instance per possible cpu (the `this_cpu_ptr` resolution
    /// indexes [`SlubState::current_cpu`]) — the kfree_nolock and
    /// rcu_sheaves deferral.
    pub deferred: [crate::defer::DeferredWork; NR_POSSIBLE_CPUS],
    /// The `slab_state` global (include/linux/slab.h:389-394 — the
    /// c.4 init chain: `DOWN` → `PARTIAL` (slub.c:8776) → `UP`
    /// (slab_common.c:1060); `FULL` only via `slab_late_init` — out of
    /// slice — recorded at init_chain.rs).
    pub slab_state: u32,
    /// The `kmem_cache` global (the descriptor cache — slub.c:8748-8749
    /// — the c.4 chain wires it: the static boot descriptor → the
    /// bootstrap result; [`CACHE_NONE`](crate::init_chain::CACHE_NONE)
    /// = the baseline's NULL).
    pub kmem_cache_id: u32,
    /// The `kmem_cache_node` global (the node-struct cache — slub.c:
    /// 8748-8749 — the same c.4 wiring).
    pub kmem_cache_node_id: u32,
    /// The fixed CPUHP callback table and per-CPU transition state.  Init
    /// chain step 13 registers `CPUHP_SLUB_DEAD` with the real
    /// [`crate::flush::slub_cpu_setup`] and
    /// [`crate::flush::slub_cpu_dead`] adapters; dispatch goes through
    /// [`crate::cpuhp::cpuhp_offline`].
    pub cpuhp: crate::cpuhp::CpuhpRegistry,
}

impl SlubState {
    /// The fresh state (the init-window defaults).
    pub const fn new() -> Self {
        Self {
            registry: CacheRegistry::new(),
            creation_rollback: [const { None }; CACHE_CAP],
            pending_descriptor: None,
            pending_percpu: None,
            pending_krealloc: None,
            vmstat: SlabVmstat {
                reclaimable_b: 0,
                unreclaimable_b: 0,
            },
            large_kmalloc: LargeKmallocTable::new(),
            sheaf_pool: SheafPool::new(),
            kmalloc_maps: KmallocSheafMaps::new(),
            gfp_allowed_mask: gfp::GFP_ALLOWED_MASK_BOOT,
            node_lists: [const { NodeLists::new() }; CACHE_CAP],
            barns: [const { Barn::new() }; CACHE_CAP],
            cache_sheaves: [const { CacheSheaves::ZERO }; CACHE_CAP],
            percpu_alloc: None,
            sheaf_locks: [const { [const { crate::lock::CpuLock::new() }; NR_POSSIBLE_CPUS] };
                CACHE_CAP],
            cpus: [
                crate::lock::CpuState::with_owner(0),
                crate::lock::CpuState::with_owner(1),
                crate::lock::CpuState::with_owner(2),
                crate::lock::CpuState::with_owner(3),
            ],
            current_cpu: BSP_CPU,
            restore_error: core::cell::Cell::new(None),
            rcu: crate::rcu::RcuQueue::new(),
            rcu_secondary: [const { crate::rcu::RcuQueue::new() }; NR_POSSIBLE_CPUS - 1],
            rcu_barriers: [const { crate::rcu::RcuBarrierNode::new() };
                crate::rcu::RCU_BARRIER_CAP],
            next_rcu_barrier_id: 0,
            cpu_online: [true; NR_POSSIBLE_CPUS],
            slub_flush: [const { crate::flush::SlubFlushWorkSlot::new() }; NR_POSSIBLE_CPUS],
            deferred: [const { crate::defer::DeferredWork::new() }; NR_POSSIBLE_CPUS],
            // The c.4 init-window defaults (the baseline's globals at
            // the kmem_cache_init entry: slab_state DOWN — slab.h:390;
            // the kmem_cache/kmem_cache_node pointers NULL — slub.c:
            // 8748-8749 wire them).
            slab_state: crate::init_chain::SLAB_STATE_DOWN,
            kmem_cache_id: crate::init_chain::CACHE_NONE,
            kmem_cache_node_id: crate::init_chain::CACHE_NONE,
            // The CPUHP_SLUB_DEAD state is registered at step 13 of
            // the chain (slub.c:8796-8797) — the fixed table is empty at
            // entry and the per-CPU snapshot matches `cpu_online`.
            cpuhp: crate::cpuhp::CpuhpRegistry::new(),
        }
    }
}

impl SlubState {
    /// Allocate through the production per-CPU backend, if one is installed.
    pub fn alloc_percpu_area(
        &mut self,
        size: u64,
        align: u64,
        reserved: bool,
        gfp: u32,
    ) -> Result<Option<percpu::PerCpuArea>, SlabError> {
        match self.percpu_alloc {
            Some(backend) => (backend.alloc)(backend.context, size, align, reserved, gfp),
            None => Ok(None),
        }
    }

    /// Release an owned dynamic area through its backend.
    /// Consume the descriptor on success and return it for retry on error.
    pub fn free_percpu_area(
        &mut self,
        area: percpu::PerCpuArea,
    ) -> Result<(), (percpu::PerCpuArea, SlabError)> {
        match self.percpu_alloc {
            Some(backend) => (backend.free)(backend.context, &area),
            None => Err(SlabError::PerCpuBackendMissing),
        }
        .map_err(|error| (area, error))
    }

    /// Select the deferred RCU queue owned by `cpu`.
    pub fn rcu_for_cpu(&mut self, cpu: usize) -> Result<&mut crate::rcu::RcuQueue, SlabError> {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        if cpu == 0 {
            Ok(&mut self.rcu)
        } else {
            Ok(&mut self.rcu_secondary[cpu - 1])
        }
    }

    /// Immutable form of [`Self::rcu_for_cpu`] for ownership observations.
    pub fn rcu_for_cpu_ref(&self, cpu: usize) -> Result<&crate::rcu::RcuQueue, SlabError> {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        if cpu == 0 {
            Ok(&self.rcu)
        } else {
            Ok(&self.rcu_secondary[cpu - 1])
        }
    }

    fn rcu_pair_fields<'a>(
        rcu: &'a mut crate::rcu::RcuQueue,
        secondary: &'a mut [crate::rcu::RcuQueue; NR_POSSIBLE_CPUS - 1],
        first: usize,
        second: usize,
    ) -> Result<(&'a mut crate::rcu::RcuQueue, &'a mut crate::rcu::RcuQueue), SlabError> {
        if first >= NR_POSSIBLE_CPUS || second >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(first.max(second)));
        }
        assert!(first != second, "RCU queue pair requires distinct CPUs");
        if first == 0 {
            let second = &mut secondary[second - 1];
            return Ok((rcu, second));
        }
        if second == 0 {
            let first = &mut secondary[first - 1];
            return Ok((first, rcu));
        }
        if first < second {
            let (left, right) = secondary.split_at_mut(second - 1);
            Ok((&mut left[first - 1], &mut right[0]))
        } else {
            let (left, right) = secondary.split_at_mut(first - 1);
            Ok((&mut right[0], &mut left[second - 1]))
        }
    }

    /// Borrow the current queue and the indexed barrier records together.
    pub(crate) fn rcu_and_barriers(
        &mut self,
        cpu: usize,
    ) -> Result<
        (
            &mut crate::rcu::RcuQueue,
            &mut [crate::rcu::RcuBarrierNode; crate::rcu::RCU_BARRIER_CAP],
        ),
        SlabError,
    > {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        let queue = if cpu == 0 {
            &mut self.rcu
        } else {
            &mut self.rcu_secondary[cpu - 1]
        };
        Ok((queue, &mut self.rcu_barriers))
    }

    /// Borrow a migration pair and the shared barrier records in one field
    /// split, so no whole-state mutable reference aliases either queue.
    pub(crate) fn rcu_pair_and_barriers(
        &mut self,
        first: usize,
        second: usize,
    ) -> Result<
        (
            &mut crate::rcu::RcuQueue,
            &mut crate::rcu::RcuQueue,
            &mut [crate::rcu::RcuBarrierNode; crate::rcu::RCU_BARRIER_CAP],
        ),
        SlabError,
    > {
        let (src, dst) =
            Self::rcu_pair_fields(&mut self.rcu, &mut self.rcu_secondary, first, second)?;
        Ok((src, dst, &mut self.rcu_barriers))
    }

    /// Migrate the modeled execution context to `cpu` only when the current
    /// live context is preemptible (IRQ enabled and no preemption-disabled
    /// section) and no lock owned by the current owner blocks the switch. An
    /// offline CPU's intentionally disabled IRQ word does not block callback
    /// handoff. Serialized `held` flags remain authoritative for the existing
    /// model; shared owner cells distinguish another CPU's ownership.
    pub fn migrate_to(&mut self, cpu: usize) -> Result<(), SlabError> {
        if cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(cpu));
        }
        if cpu == self.current_cpu {
            return Ok(());
        }
        let current = self.current_cpu;
        let owner = self.cpus[current].owner;
        let blocked = (!self.cpus[current].interrupts_enabled() && self.cpu_online[current])
            || self.cpus[current].preempt_depth() != 0
            || self.sheaf_locks.iter().any(|locks| {
                locks
                    .iter()
                    .any(|lock| lock.held || lock.shared_owner() == owner)
            })
            || self.node_lists.iter().any(|node| {
                node.list_lock.held
                    || node.preempt_depth != 0
                    || node.list_lock.shared_owner() == owner
            })
            || self.barns.iter().any(|barn| {
                barn.lock.held || barn.preempt_depth != 0 || barn.lock.shared_owner() == owner
            });
        if blocked {
            return Err(SlabError::CpuMigrationBlocked(current));
        }
        self.current_cpu = cpu;
        Ok(())
    }

    /// Run `f` in `cpu` and restore the previous CPU on every return,
    /// including callback unwinding.  If the callback itself fails and
    /// restoration also fails, the callback error is retained in
    /// [`Self::restore_error`] and the restoration error is returned; neither
    /// failure is suppressed.
    pub fn with_cpu<T>(
        &mut self,
        cpu: usize,
        f: impl FnOnce(&mut Self) -> Result<T, SlabError>,
    ) -> Result<T, SlabError> {
        self.restore_error.set(None);
        let previous = self.current_cpu;
        self.migrate_to(cpu)?;
        let mut guard = CpuRestoreGuard {
            state: self,
            previous,
            armed: true,
        };
        let result = f(&mut *guard.state);
        // The callback returned normally.  Disarm the panic guard and use the
        // ordinary error-aware restoration path below; if the callback
        // unwinds, the guard remains armed and performs the best-effort restore.
        guard.armed = false;
        let restore = guard.state.migrate_to(previous);
        drop(guard);
        match (result, restore) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), Ok(())) => Err(error),
            (Ok(_), Err(error)) => Err(error),
            (Err(original), Err(restore)) => {
                self.restore_error.set(Some(original));
                Err(restore)
            }
        }
    }

    /// Retain the original error when lock cleanup also fails.
    pub(crate) fn set_restore_error(&self, error: SlabError) {
        self.restore_error.set(Some(error));
    }

    /// The original error retained by a dual-failure scoped migration.
    pub fn restore_error(&self) -> Option<SlabError> {
        self.restore_error.get()
    }
}

/// Restore the scoped CPU if the callback unwinds before the ordinary
/// error-aware restoration path can run.
struct CpuRestoreGuard<'a> {
    state: &'a mut SlubState,
    previous: usize,
    armed: bool,
}

impl Drop for CpuRestoreGuard<'_> {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        if let Err(error) = self.state.migrate_to(self.previous) {
            // Do not replace the active panic with a second panic.  Retain the
            // restoration failure so the caller can inspect and recover it.
            self.state.set_restore_error(error);
        }
    }
}

impl Default for SlubState {
    fn default() -> Self {
        Self::new()
    }
}

/// The node id boundary check (single node — the c.1 convention).
fn check_node(node: i32) -> Result<(), SlabError> {
    if node != NUMA_NO_NODE && node != 0 {
        return Err(SlabError::UnexpectedNode(node));
    }
    Ok(())
}

/// The cache geometry snapshot (the Copy escape — the charging
/// recursion takes `&mut SlubState`; the geometry is immutable during
/// an allocation — recorded). (pub — the c.3 free path.)
pub fn cache_snapshot(state: &SlubState, cache_id: u32) -> Result<KmemCache, SlabError> {
    Ok(*state.registry.get(cache_id)?)
}

impl SlubState {
    /// `local_lock` on the CURRENT cpu's sheaf lock of the cache
    /// (blocking upstream; the model fails loud if already held).
    pub fn sheaf_lock(&mut self, cache_id: u32) -> Result<(), SlabError> {
        let cpu = self.current_cpu;
        self.sheaf_locks[cache_id as usize][cpu].lock(&mut self.cpus[cpu])?;
        Ok(())
    }

    /// `local_trylock` on the CURRENT cpu's sheaf lock of the cache.
    pub fn sheaf_trylock(&mut self, cache_id: u32) -> bool {
        let cpu = self.current_cpu;
        self.sheaf_locks[cache_id as usize][cpu].trylock(&mut self.cpus[cpu])
    }

    /// `local_unlock` on the CURRENT cpu's sheaf lock of the cache.
    pub fn sheaf_unlock(&mut self, cache_id: u32) -> Result<(), SlabError> {
        let cpu = self.current_cpu;
        self.sheaf_locks[cache_id as usize][cpu].unlock(&mut self.cpus[cpu])?;
        Ok(())
    }

    /// Shared trylock on a specific per-CPU sheaf lock.  The lock index and
    /// owner are explicit so concurrent callers do not need to share the
    /// serialized `SlubState` or its preemption accounting.
    pub fn sheaf_trylock_shared(&self, cache_id: u32, lock_cpu: usize, owner: usize) -> bool {
        if cache_id as usize >= self.registry.len() || lock_cpu >= NR_POSSIBLE_CPUS {
            return false;
        }
        self.sheaf_locks[cache_id as usize][lock_cpu].trylock_shared(owner)
    }

    /// Shared unlock on a specific per-CPU sheaf lock.
    pub fn sheaf_unlock_shared(
        &self,
        cache_id: u32,
        lock_cpu: usize,
        owner: usize,
    ) -> Result<(), SlabError> {
        if cache_id as usize >= self.registry.len() {
            return Err(SlabError::CacheIdOutOfRange(cache_id));
        }
        if lock_cpu >= NR_POSSIBLE_CPUS {
            return Err(SlabError::CpuOutOfRange(lock_cpu));
        }
        self.sheaf_locks[cache_id as usize][lock_cpu].unlock_shared(owner)
    }

    /// Shared trylock on a node-list owner cell.
    pub fn node_trylock_shared(&self, cache_id: u32, owner: usize) -> bool {
        if cache_id as usize >= self.registry.len() {
            return false;
        }
        self.node_lists[cache_id as usize]
            .list_lock
            .trylock_shared(owner)
    }

    /// Shared unlock on a node-list owner cell.
    pub fn node_unlock_shared(&self, cache_id: u32, owner: usize) -> Result<(), SlabError> {
        if cache_id as usize >= self.registry.len() {
            return Err(SlabError::CacheIdOutOfRange(cache_id));
        }
        self.node_lists[cache_id as usize]
            .list_lock
            .unlock_shared(owner)
    }

    /// Shared trylock on a barn owner cell.
    pub fn barn_trylock_shared(&self, cache_id: u32, owner: usize) -> bool {
        if cache_id as usize >= self.registry.len() {
            return false;
        }
        self.barns[cache_id as usize].lock.trylock_shared(owner)
    }

    /// Shared unlock on a barn owner cell.
    pub fn barn_unlock_shared(&self, cache_id: u32, owner: usize) -> Result<(), SlabError> {
        if cache_id as usize >= self.registry.len() {
            return Err(SlabError::CacheIdOutOfRange(cache_id));
        }
        self.barns[cache_id as usize].lock.unlock_shared(owner)
    }

    /// `local_trylock_irqsave` on the CURRENT cpu's sheaf lock.
    pub fn sheaf_trylock_irqsave(&mut self, cache_id: u32) -> Option<bool> {
        let cpu = self.current_cpu;
        self.sheaf_locks[cache_id as usize][cpu].trylock_irqsave(&mut self.cpus[cpu])
    }

    /// `local_unlock_irqrestore` on the CURRENT cpu's sheaf lock.
    pub fn sheaf_unlock_irqrestore(
        &mut self,
        cache_id: u32,
        saved_enabled: bool,
    ) -> Result<(), SlabError> {
        let cpu = self.current_cpu;
        self.sheaf_locks[cache_id as usize][cpu]
            .unlock_irqrestore(&mut self.cpus[cpu], saved_enabled)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// init_percpu_sheaves (slub.c:7804-7840).
// ---------------------------------------------------------------------------

/// `init_percpu_sheaves(s)` (slub.c:7804-7840) — the per-cache sheaf
/// initialization (the cache-creation path — the c.4 init chain calls
/// it per created cache).
///
/// The baseline flow (cited):
/// 1. `static struct slab_sheaf bootstrap_sheaf = {}` — the shared
///    static zero-capacity sheaf (slub.c:7805).
/// 2. `for_each_possible_cpu(cpu)`: the `local_trylock_init` (the lock
///    init — dead single-threaded, recorded); then:
///    - `!s->sheaf_capacity` → `pcs->main = &bootstrap_sheaf` (the
///      shared static — zero size → the fast-path alloc fails; the
///      slow paths recognize it via `s->sheaf_capacity`; the model:
///      the [`SHEAF_BOOTSTRAP`] sentinel).
///    - else → `pcs->main = alloc_empty_sheaf(s, GFP_KERNEL,
///      SLAB_ALLOC_DEFAULT)` (the charging recursion); the failure →
///      `-ENOMEM` (the cache-creation failure — the model:
///      [`SlabError::SheafBootstrapFailed`]; recorded unreachable in
///      the slice's buddy window).
///
/// The model: all [`NR_POSSIBLE_CPUS`] entries (the init discipline —
/// the alloc path uses [`BSP_CPU`]).
pub fn init_percpu_sheaves(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
) -> Result<(), SlabError> {
    let dynamic = state.cache_sheaves[cache_id as usize].percpu.is_dynamic();
    let s = cache_snapshot(state, cache_id)?;
    for cpu in 0..NR_POSSIBLE_CPUS {
        if s.sheaf_capacity == 0 {
            state.cache_sheaves[cache_id as usize].percpu[cpu].main = SHEAF_BOOTSTRAP;
        } else if dynamic {
            match alloc_empty_sheaf_address(
                state,
                model,
                zonelist,
                cache_id,
                GFP_KERNEL,
                SLAB_ALLOC_DEFAULT,
            )? {
                Some(address) if address != 0 => {
                    state.cache_sheaves[cache_id as usize].percpu[cpu].main = address;
                }
                _ => return Err(SlabError::SheafBootstrapFailed),
            }
        } else {
            match alloc_empty_sheaf(
                state,
                model,
                zonelist,
                cache_id,
                GFP_KERNEL,
                SLAB_ALLOC_DEFAULT,
            )? {
                Some(id) => {
                    state.cache_sheaves[cache_id as usize].percpu[cpu].main = id;
                }
                None => return Err(SlabError::SheafBootstrapFailed),
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// __alloc_empty_sheaf / alloc_empty_sheaf / free_empty_sheaf
// (slub.c:2808-2872).
// ---------------------------------------------------------------------------

/// `__alloc_empty_sheaf(s, gfp, alloc_flags, capacity)`
/// (slub.c:2808-2831) — the sheaf allocation core.
///
/// The baseline flow (cited):
/// 1. "Prevent recursion to the same cache, or a deep stack of kmallocs
///    of varying sizes (sheaf capacity might differ for each kmalloc
///    size bucket)": `s->flags & SLAB_KMALLOC` → `alloc_flags |=
///    SLAB_ALLOC_NO_RECURSE`.
/// 2. `sheaf_size = struct_size(sheaf, objects, capacity)` =
///    [`SLAB_SHEAF_OBJECTS_OFFSET`] + capacity * 8.
/// 3. `sheaf = kmalloc_flags(sheaf_size, gfp | __GFP_ZERO, alloc_flags,
///    NUMA_NO_NODE)` — the kmalloc charging ([`kmalloc_charge`] — the
///    `__do_kmalloc_node` recursion); the failure → NULL.
/// 4. `sheaf->cache = s`; [stat(SHEAF_ALLOC) — SLUB_STATS off].
///
/// The model: the charging address is DISCARDED — the pool slot
/// abstracts the kmalloc'd sheaf memory (recorded: the sheaf pointer
/// is internal; the charging path is the observable accounting). The
/// `__GFP_ZERO` → the pool slot zero-init by construction (faithful).
fn __alloc_empty_sheaf_inner(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    alloc_flags: u32,
    capacity: u32,
) -> Result<Option<(u64, u64)>, SlabError> {
    let s = cache_snapshot(state, cache_id)?;

    // 1. the recursion prevention.
    let mut alloc_flags = alloc_flags;
    if s.flags & SLAB_KMALLOC != 0 {
        alloc_flags |= SLAB_ALLOC_NO_RECURSE;
    }

    // 2. the sheaf size.
    let sheaf_size = capacity
        .checked_mul(SIZEOF_VOID_P)
        .and_then(|objects| SLAB_SHEAF_OBJECTS_OFFSET.checked_add(objects))
        .ok_or(SlabError::SheafCapacityTooLarge(capacity))?;

    // 3. the kmalloc charging (the __GFP_ZERO strip is the caller's —
    //    alloc_empty_sheaf; the charging adds __GFP_ZERO here).
    let charged = kmalloc_charge_tracked(
        state,
        model,
        zonelist,
        sheaf_size,
        gfp | gfp::GFP_ZERO,
        alloc_flags,
        NUMA_NO_NODE,
    )?;
    if charged.is_none() {
        return Ok(None);
    }

    // 4. the pool slot + the charged-object tracking (the d.3a-trace-2
    //    fix — design §3.14 (xi): the frozen free_empty_sheaf kfree's
    //    the sheaf memory → the object returns to its SOURCE cache's
    //    sheaf (free_to_pcs); the model tracks the charging address +
    //    the source cache (the sheaf_size decode — the same decode
    //    kmalloc_charge used) so the release models the return.
    let charged = charged.expect("charging succeeded above");
    let charged_obj = charged.addr;
    let mem_cache_id = charged.cache_id;
    let id = if capacity > SHEAF_CAP as u32 {
        state.sheaf_pool.alloc_oversize(cache_id, capacity)
    } else {
        state.sheaf_pool.alloc(cache_id, capacity)
    };
    let id = match id {
        Ok(id) => id,
        Err(error) => {
            if let Err(free_error) =
                crate::large::kfree(state, model, zonelist, mem_cache_id, charged_obj)
            {
                state.set_restore_error(error);
                return Err(free_error);
            }
            return Err(error);
        }
    };
    {
        let sheaf = state.sheaf_pool.get_mut(id)?;
        sheaf.charged_obj = charged_obj;
        sheaf.mem_cache_id = mem_cache_id;
    }
    Ok(Some((id, charged_obj)))
}

/// `__alloc_empty_sheaf` returns the inline model's pool ID.  The address
/// variant below is used only by a dynamic per-CPU area, whose pointer slots
/// carry the charged sheaf-memory address.
pub fn __alloc_empty_sheaf(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    alloc_flags: u32,
    capacity: u32,
) -> Result<Option<u64>, SlabError> {
    Ok(
        __alloc_empty_sheaf_inner(state, model, zonelist, cache_id, gfp, alloc_flags, capacity)?
            .map(|(id, _)| id),
    )
}

/// Allocate a sheaf and return its real charged-memory address for a dynamic
/// per-CPU pointer slot.
pub fn __alloc_empty_sheaf_address(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    alloc_flags: u32,
    capacity: u32,
) -> Result<Option<u64>, SlabError> {
    Ok(
        __alloc_empty_sheaf_inner(state, model, zonelist, cache_id, gfp, alloc_flags, capacity)?
            .map(|(_, address)| address),
    )
}

/// `alloc_empty_sheaf(s, gfp, alloc_flags)` (slub.c:2833-2841) — the
/// public sheaf allocation.
///
/// The baseline flow (cited):
/// 1. `alloc_flags & SLAB_ALLOC_NO_RECURSE` → NULL (the recursion
///    guard — the `__pcs_replace_empty_main` slow path re-entry).
/// 2. `gfp &= ~OBJCGS_CLEAR_MASK` (the charging gfp strip — the sheaf
///    charging never carries DMA/RECLAIMABLE/ACCOUNT/NOFAIL/THISNODE/
///    COMP).
/// 3. `__alloc_empty_sheaf(s, gfp, alloc_flags, s->sheaf_capacity)`.
pub fn alloc_empty_sheaf(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    alloc_flags: u32,
) -> Result<Option<u64>, SlabError> {
    // 1. the recursion guard.
    if alloc_flags & SLAB_ALLOC_NO_RECURSE != 0 {
        return Ok(None);
    }
    // 2. the gfp strip.
    let gfp = gfp & !OBJCGS_CLEAR_MASK;
    // 3. the core (the cache's sheaf_capacity).
    let capacity = state.registry.get(cache_id)?.sheaf_capacity;
    __alloc_empty_sheaf(state, model, zonelist, cache_id, gfp, alloc_flags, capacity)
}

/// Address-returning form of [`alloc_empty_sheaf`] for dynamic per-CPU
/// pointer slots.  The recursion and GFP filtering are identical.
pub fn alloc_empty_sheaf_address(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    alloc_flags: u32,
) -> Result<Option<u64>, SlabError> {
    if alloc_flags & SLAB_ALLOC_NO_RECURSE != 0 {
        return Ok(None);
    }
    let gfp = gfp & !OBJCGS_CLEAR_MASK;
    let capacity = state.registry.get(cache_id)?.sheaf_capacity;
    __alloc_empty_sheaf_address(state, model, zonelist, cache_id, gfp, alloc_flags, capacity)
}

/// `__free_empty_sheaf(s, sheaf, free_flags)` / `free_empty_sheaf`
/// (slub.c:2843-2872) — the sheaf free.
///
/// The baseline flow (cited): the SLAB_KMALLOC codetag marking (dead —
/// no obj_exts); `VM_WARN_ON_ONCE(sheaf->size > 0)` (the flush precedes
/// → size 0 — never fires in the flow); the `SLAB_FREE_NOLOCK` branch
/// (dead — DEFAULT); `kfree(sheaf)` → the model: the pool slot release
/// (the re-zero — recorded).
pub fn free_empty_sheaf(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    sheaf_id: u64,
) -> Result<(), SlabError> {
    // The frozen `kfree(sheaf)` (slub.c:2843-2872): the sheaf-MEMORY
    // object returns to its SOURCE cache's sheaf (free_to_pcs → the
    // k512 main +1 in the kmalloc-128 case — the d.3a-trace-2 fix,
    // design §3.14 (xi)). The model: kmem_cache_free the charged object
    // (the source-cache sheaf return), then the slot release. The
    // charged_obj == 0 guard: the directly-allocated (test) slots carry
    // no charging address (the __alloc_empty_sheaf path sets it).
    let (charged_obj, mem_cache_id) = {
        let sheaf = state.sheaf_pool.get(sheaf_id)?;
        (sheaf.charged_obj, sheaf.mem_cache_id)
    };
    if charged_obj != 0 {
        crate::large::kfree(state, model, zonelist, mem_cache_id, charged_obj)?;
    }
    state.sheaf_pool.release(sheaf_id)
}

/// Restore uncommitted objects after a grouped-free error. `original` is the
/// pristine input and `working` is the compacted array used by the builder.
/// Match identities with multiplicity so swaps cannot reorder the restored
/// sequence, and place it after the untouched `prefix` in the sheaf.
pub(crate) fn restore_uncommitted_objects(
    sheaf: &mut Sheaf,
    prefix: usize,
    original: &[u64],
    working: &[u64],
    remaining: usize,
) -> Result<(), SlabError> {
    if remaining > original.len() || remaining > working.len() || original.len() > SHEAF_CAP {
        return Err(SlabError::ObjectIndexOutOfRange(remaining as u32));
    }
    let mut restored = [0u64; SHEAF_CAP];
    let mut matched = [false; SHEAF_CAP];
    let mut restored_len = 0;
    for &object in original {
        let mut found = None;
        for index in 0..remaining {
            if !matched[index] && working[index] == object {
                found = Some(index);
                break;
            }
        }
        if let Some(index) = found {
            matched[index] = true;
            restored[restored_len] = object;
            restored_len += 1;
        }
    }
    if restored_len != remaining {
        return Err(SlabError::ObjectIndexOutOfRange(remaining as u32));
    }
    let restored_size = prefix
        .checked_add(remaining)
        .ok_or(SlabError::ObjectIndexOutOfRange(remaining as u32))?;
    if restored_size > SHEAF_CAP {
        return Err(SlabError::ObjectIndexOutOfRange(remaining as u32));
    }
    sheaf.objects[prefix..restored_size].copy_from_slice(&restored[..remaining]);
    sheaf.size = restored_size as u32;
    Ok(())
}

/// Validate the fixed buffer bound used by the flush family before any
/// buffer access or size reduction. The pin does not impose a cache-capacity
/// check on these paths; RCU and bootstrap fixtures can use capacity-zero
/// caches with manually allocated sheaves.
pub(crate) fn validate_sheaf_flush_size(size: u32) -> Result<(), SlabError> {
    if size as usize > SHEAF_CAP {
        return Err(SlabError::SheafCapacityTooLarge(size));
    }
    Ok(())
}

/// `sheaf_flush_unused(s, sheaf)` (slub.c:2984-2993) — the unused-
/// object flush (the refill-failure path of
/// `__pcs_replace_empty_main`).
///
/// The baseline flow (cited): `!sheaf->size` → return;
/// `stat_add(s, SHEAF_FLUSH, sheaf->size)` (SLUB_STATS off);
/// `__kmem_cache_free_bulk(s, sheaf->size, &sheaf->objects[0])`;
/// `sheaf->size = 0`.
///
/// The model: the objects copied to a scratch buffer (the baseline
/// mutates the sheaf array in place via the detached-freelist swaps —
/// the post-flush array contents are unobservable (size 0) — recorded).
///
/// RECORDED REACHABILITY: the refill-failure path (the only c.2 caller)
/// fires only when `refill_objects` returns < to_fill — which requires
/// `new_slab` failure (the buddy exhaustion) — outside the golden
/// profile's buddy window. Modeled faithfully anyway (the differential
/// test M-B.13d confirms).
pub fn sheaf_flush_unused(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    sheaf_id: u64,
) -> Result<(), SlabError> {
    let size = state.sheaf_pool.get(sheaf_id)?.size;
    validate_sheaf_flush_size(size)?;
    if size == 0 {
        return Ok(());
    }
    let mut original = [0u64; SHEAF_CAP];
    original[..size as usize]
        .copy_from_slice(&state.sheaf_pool.get(sheaf_id)?.objects[..size as usize]);
    validate_bulk_objects(state, model, cache_id, &original[..size as usize])?;
    let mut working = original;
    let mut remaining = size as usize;
    let result = __kmem_cache_free_bulk_with_remainder(
        state,
        model,
        cache_id,
        &mut working[..size as usize],
        &mut remaining,
    );
    if let Err(error) = result {
        let sheaf = state.sheaf_pool.get_mut(sheaf_id)?;
        restore_uncommitted_objects(
            sheaf,
            0,
            &original[..size as usize],
            &working[..size as usize],
            remaining,
        )?;
        return Err(error);
    }
    state.sheaf_pool.get_mut(sheaf_id)?.size = 0;
    Ok(())
}

// ---------------------------------------------------------------------------
// The detached freelist + __slab_free + __kmem_cache_free_bulk
// (slub.c:5764-5924, 7227-7330).
// ---------------------------------------------------------------------------

/// `struct detached_freelist` (slub.c:7227-7233) — the grouped free
/// batch. The model: the chain in TAKE order (chain[0] = the first
/// taken = the baseline's `df->tail`; the baseline's `df->freelist`
/// HEAD = chain[chain_len - 1] — the baseline prepends each kept
/// object). The chain = the slab-local object indices (the
/// index-space materialization of the baseline's in-object next-pointer
/// writes — recorded).
#[derive(Clone, Copy, Debug)]
pub struct DetachedFreelist {
    /// `df->s` — the cache id.
    pub cache_id: u32,
    /// `df->slab` — the base pfn.
    pub base_pfn: u64,
    /// The chain in take order (tail first).
    pub chain: [u32; MAX_OBJS_PER_SLAB],
    /// The chain length (`df->cnt`).
    pub chain_len: u32,
}

impl DetachedFreelist {
    /// The empty state (the `!df.slab` guard — the s == NULL kfree
    /// path; dead for the c.2 callers — s given).
    pub const NONE: DetachedFreelist = DetachedFreelist {
        cache_id: KMALLOC_CACHE_MISSING,
        base_pfn: 0,
        chain: [0; MAX_OBJS_PER_SLAB],
        chain_len: 0,
    };

    /// `df->tail` — the first taken (chain[0]).
    pub const fn tail(&self) -> u32 {
        self.chain[0]
    }

    /// `df->freelist` — the chain HEAD (the last taken).
    pub const fn head(&self) -> u32 {
        self.chain[(self.chain_len - 1) as usize]
    }

    /// `df->cnt` — the chain length.
    pub const fn cnt(&self) -> u32 {
        self.chain_len
    }
}

/// `virt_to_slab(object)` (slub.c:2098 et al. — the page→slab
/// lookup) — the model (B4a): the `page_slab()` membership cast
/// (mm/slab.h:172-182 — compound_head + the `PGTY_slab` gate) via
/// [`crate::slabmem::page_slab_of_addr`]; the base pfn key IS the
/// identity (no side-table lookup). Fail-loud on a missing slab
/// (the `page_slab()`-miss analogue, carrier [`SlabError::SlabNotFound`]
/// keyed by `addr`): an address whose pfn has NO struct page record
/// is the pin's `pfn_valid` miss — never a slab — so the raw
/// [`SlabError::PfnUnbacked`] maps to the slab-miss carrier here.
/// (pub — the c.3 free path's `kmem_cache_free`/`slab_free` entry.)
pub fn virt_to_slab(model: &BuddyObjModel<'_>, addr: u64) -> Result<u64, SlabError> {
    crate::slabmem::page_slab_of_addr(model, addr).map_err(|e| match e {
        SlabError::PfnUnbacked(_) => SlabError::SlabNotFound(addr),
        e => e,
    })
}

/// Validate every object in a bulk-free batch before any group can commit.
/// This keeps invalid addresses from causing partial ownership loss; valid
/// batches retain the existing grouped-free path.
pub(crate) fn validate_bulk_objects(
    state: &SlubState,
    model: &BuddyObjModel<'_>,
    cache_id: u32,
    p: &[u64],
) -> Result<(), SlabError> {
    let s = cache_snapshot(state, cache_id)?;
    for &object in p {
        let base = virt_to_slab(model, object)?;
        let idx = crate::slab::object_index(base, s.size, object)?;
        let objects = crate::slabmem::objects(model, base)?;
        if idx >= objects || idx as usize >= MAX_OBJS_PER_SLAB {
            return Err(SlabError::ObjectIndexOutOfRange(idx));
        }
    }
    Ok(())
}

/// Validate the lookups that `kmem_cache_free` performs before `slab_free`.
/// Later free-path failures remain caller-owned; this only prevents an
/// invalid charged object from being discovered after barn lists are detached.
fn preflight_charged_object(
    state: &SlubState,
    model: &BuddyObjModel<'_>,
    sheaf: &Sheaf,
) -> Result<(), SlabError> {
    if sheaf.charged_obj == 0 {
        return Ok(());
    }
    if sheaf.mem_cache_id == KMALLOC_CACHE_MISSING {
        let pfn = sheaf.charged_obj >> crate::geometry::PAGE_SHIFT;
        if state.large_kmalloc.base_at(pfn).is_none() {
            return Err(SlabError::SlabNotFound(sheaf.charged_obj));
        }
        return Ok(());
    }
    let base = virt_to_slab(model, sheaf.charged_obj)?;
    let recorded_cache = crate::slabmem::cache_id(model, base)?;
    if recorded_cache != sheaf.mem_cache_id {
        return Err(SlabError::ObjectCacheMismatch(
            sheaf.charged_obj,
            sheaf.mem_cache_id,
            recorded_cache,
        ));
    }
    Ok(())
}

/// Validate every barn sheaf before `barn_shrink` detaches any list. The
/// partial and full entries are flushed, and the empty entries are released;
/// validating all three keeps an invalid object from stranding barn ownership.
pub(crate) fn preflight_barn_shrink(
    state: &SlubState,
    model: &BuddyObjModel<'_>,
    cache_id: u32,
) -> Result<(), SlabError> {
    let barn = &state.barns[cache_id as usize];
    // The blocking barn lock is acquired before barn_shrink reads or detaches
    // its lists. Do not let validation hide that fail-loud contention result.
    if barn.lock.busy() {
        return Err(SlabError::LocalLockContended);
    }
    let partial = (barn.sheaf_partial != SHEAF_NONE).then_some(barn.sheaf_partial);
    for id in partial
        .into_iter()
        .chain(barn.full[..barn.full_len].iter().copied())
        .chain(barn.empty[..barn.empty_len].iter().copied())
    {
        let sheaf = state.sheaf_pool.get(id)?;
        validate_sheaf_flush_size(sheaf.size)?;
        validate_bulk_objects(
            state,
            model,
            cache_id,
            &sheaf.objects[..sheaf.size as usize],
        )?;
        preflight_charged_object(state, model, sheaf)?;
    }
    Ok(())
}

/// `build_detached_freelist(s, size, p, df)` (slub.c:7248-7310) — the
/// progressive slab-grouping scan.
///
/// The baseline flow (cited):
/// 1. `lookahead = 3`; `object = p[--size]` (the LAST element);
///    `slab = page_slab(virt_to_page(object))`; the `!s` branch (the
///    kfree large path — dead: s given) → `df->slab`/`df->s`.
/// 2. `df->tail = object; df->freelist = object; df->cnt = 1`;
///    `set_freepointer(df->s, object, NULL)` (the chain start).
/// 3. `same = size`; the loop: `object = p[--size]`; same slab →
///    `set_freepointer(object, df->freelist); df->freelist = object;
///    df->cnt++; same--; if (size != same) swap(p[size], p[same])`
///    (the kept object slides out of the returned region, the
///    previously-skipped one slides in); else the look-ahead
///    decrement (`!--lookahead` → break).
/// 4. return `same` (the remaining count — the caller continues with
///    p[0..same]).
///
/// The model: the chain = the take-order index sequence
/// ([`DetachedFreelist`]); the compaction swap on the u64 address
/// buffer (faithful — the returned region order is observable through
/// the caller's continuation).
pub fn build_detached_freelist(
    state: &mut SlubState,
    model: &BuddyObjModel<'_>,
    cache_id: u32,
    p: &mut [u64],
    mut size: usize,
    df: &mut DetachedFreelist,
) -> Result<usize, SlabError> {
    let s = cache_snapshot(state, cache_id)?;
    let stride = s.size;

    // The pin's callers reject zero and provide `size` entries. Keep the
    // public safe slice API fail-loud before the first tail access.
    if size == 0 {
        return Err(SlabError::FreelistEmpty);
    }
    if size > p.len() {
        // The model's error payload uses u32 counts. Saturate only that
        // diagnostic value for inputs outside its representable domain;
        // the bounds check itself still fails before any access.
        let requested = u32::try_from(size).unwrap_or(u32::MAX);
        return Err(SlabError::OutputBufferTooSmall(p.len(), requested));
    }

    // 1. the first take (from the tail).
    size -= 1;
    let object = p[size];
    let base_pfn = virt_to_slab(model, object)?;

    // [The !s branch (the kfree large path — free_large_kmalloc): dead
    //  (s given — the flush/bulk callers). The is_kfence_address: dead.]

    // 2. the chain start.
    let tail_idx = object_index(base_pfn, stride, object)?;
    df.cache_id = cache_id;
    df.base_pfn = base_pfn;
    df.chain[0] = tail_idx;
    df.chain_len = 1;
    // [set_freepointer(df->s, object, NULL) — the chain start; the
    //  model materializes it at the __slab_free merge.]

    // 3. the scan + the compaction.
    let mut lookahead = 3;
    let mut same = size;
    while size != 0 {
        size -= 1;
        let object = p[size];
        let b_pfn = virt_to_slab(model, object)?;
        if b_pfn == base_pfn {
            // The kept object → the chain prepend.
            let idx = object_index(b_pfn, stride, object)?;
            if df.chain_len as usize >= MAX_OBJS_PER_SLAB {
                return Err(SlabError::ObjectsOverflow(df.chain_len));
            }
            df.chain[df.chain_len as usize] = idx;
            df.chain_len += 1;
            same -= 1;
            if size != same {
                p.swap(size, same);
            }
            continue;
        }
        // Limit look ahead search.
        lookahead -= 1;
        if lookahead == 0 {
            break;
        }
    }

    // 4. the remaining count.
    Ok(same)
}

/// Remainder-aware form of `build_detached_freelist`. On success, `remaining`
/// is the unprocessed suffix. On error, it also includes the current group,
/// which has not been committed to the slab freelist.
pub(crate) fn build_detached_freelist_with_remainder(
    state: &mut SlubState,
    model: &BuddyObjModel<'_>,
    cache_id: u32,
    p: &mut [u64],
    mut size: usize,
    df: &mut DetachedFreelist,
    remaining: &mut usize,
) -> Result<usize, SlabError> {
    *remaining = size;
    let s = cache_snapshot(state, cache_id)?;
    let stride = s.size;
    if size == 0 {
        return Err(SlabError::FreelistEmpty);
    }
    if size > p.len() {
        let requested = u32::try_from(size).unwrap_or(u32::MAX);
        return Err(SlabError::OutputBufferTooSmall(p.len(), requested));
    }

    size -= 1;
    let object = p[size];
    let base_pfn = virt_to_slab(model, object)?;
    let tail_idx = crate::slab::object_index(base_pfn, stride, object)?;
    df.cache_id = cache_id;
    df.base_pfn = base_pfn;
    df.chain[0] = tail_idx;
    df.chain_len = 1;
    *remaining = size + df.chain_len as usize;

    let mut lookahead = 3;
    let mut same = size;
    while size != 0 {
        size -= 1;
        let object = p[size];
        *remaining = same + df.chain_len as usize;
        let b_pfn = virt_to_slab(model, object)?;
        if b_pfn == base_pfn {
            let idx = crate::slab::object_index(b_pfn, stride, object)?;
            if df.chain_len as usize >= MAX_OBJS_PER_SLAB {
                return Err(SlabError::ObjectsOverflow(df.chain_len));
            }
            df.chain[df.chain_len as usize] = idx;
            df.chain_len += 1;
            same -= 1;
            *remaining = same + df.chain_len as usize;
            if size != same {
                p.swap(size, same);
            }
            continue;
        }
        lookahead -= 1;
        if lookahead == 0 {
            break;
        }
    }
    *remaining = same;
    Ok(same)
}

pub(crate) mod sealed {
    pub trait Sealed {}
}

impl sealed::Sealed for SlubState {}

/// The state fields needed by the slab-free and deferred-release operations.
/// Serialized and shared owners implement the same operations without
/// duplicating their memory-path logic. The sealed supertrait prevents
/// external implementations with inconsistent cache/node ownership.
pub trait SlabFreeState: sealed::Sealed {
    fn cache_snapshot(&self, cache_id: u32) -> Result<KmemCache, SlabError>;
    fn node_lists(&mut self) -> &mut [NodeLists; CACHE_CAP];
    fn rcu(&mut self) -> &mut crate::rcu::RcuQueue;
    fn defer_slab_rcu(
        &mut self,
        model: &mut buddy::BuddyObjModel<'_>,
        pfn: u64,
        cache_id: u32,
    ) -> Result<(), SlabError> {
        self.rcu().defer_slab(model, pfn, cache_id)
    }
    fn validate_slab_defer_rcu(
        &mut self,
        model: &buddy::BuddyObjModel<'_>,
        pfn: u64,
    ) -> Result<(), SlabError> {
        let context = crate::rcu::RcuContext::slab_only(model);
        self.rcu().validate_slab_defer_ctx(pfn, &context)
    }
    fn vmstat(&mut self) -> &mut SlabVmstat;
    fn record_restore_error(&self, error: SlabError);
}

impl SlabFreeState for SlubState {
    fn cache_snapshot(&self, cache_id: u32) -> Result<KmemCache, SlabError> {
        cache_snapshot(self, cache_id)
    }

    fn node_lists(&mut self) -> &mut [NodeLists; CACHE_CAP] {
        &mut self.node_lists
    }

    fn rcu(&mut self) -> &mut crate::rcu::RcuQueue {
        let cpu = self.current_cpu;
        self.rcu_for_cpu(cpu)
            .expect("SlubState current_cpu is outside the possible-CPU set")
    }

    fn defer_slab_rcu(
        &mut self,
        model: &mut buddy::BuddyObjModel<'_>,
        pfn: u64,
        cache_id: u32,
    ) -> Result<(), SlabError> {
        let cpu = self.current_cpu;
        let (queue, barriers) = self.rcu_and_barriers(cpu)?;
        queue.defer_slab_ctx(
            pfn,
            cache_id,
            &mut crate::rcu::RcuContextMut::new(model, barriers),
        )
    }

    fn validate_slab_defer_rcu(
        &mut self,
        model: &buddy::BuddyObjModel<'_>,
        pfn: u64,
    ) -> Result<(), SlabError> {
        let cpu = self.current_cpu;
        let (queue, barriers) = self.rcu_and_barriers(cpu)?;
        let context = crate::rcu::RcuContext::new(model, barriers);
        queue.validate_slab_defer_ctx(pfn, &context)
    }

    fn vmstat(&mut self) -> &mut SlabVmstat {
        &mut self.vmstat
    }

    fn record_restore_error(&self, error: SlabError) {
        self.restore_error.set(Some(error));
    }
}

/// `__slab_free(s, slab, head, tail, cnt, addr)` (slub.c:5801-5905) —
/// the free state machine.
///
/// The baseline flow (cited):
/// 1. [SLUB_TINY/debug → `free_to_partial_list`: dead (the debug
///    gates).]
/// 2. the update loop: `old.freelist = slab->freelist`;
///    `was_full = (old.freelist == NULL)`; `set_freepointer(s, tail,
///    old.freelist)` (the detached chain merges onto the existing
///    freelist); `new.freelist = head; new.inuse -= cnt`;
///    `!new.inuse || was_full` → the speculative `n->list_lock` +
///    `on_node_partial = slab_test_node_partial(slab)`; the cmpxchg
///    retry (single-threaded → the first iteration succeeds —
///    recorded).
/// 3. `!n` (the slab was already partial and non-empty) → return (no
///    list manipulation).
/// 4. `!was_full && !on_node_partial` → return (partial but off the
///    list — no manipulation).
/// 5. `!new.inuse && n->nr_partial >= s->min_partial` → `slab_empty`:
///    `!was_full` → `remove_partial`; `discard_slab` (the
///    `dec_slabs_node` + `free_slab` — the vmstat unaccount + the
///    buddy return + the entry clear — c.1).
/// 6. else `was_full` → `add_partial(n, slab, ADD_TO_TAIL)`.
///
/// The model: the chain write = the index-space links (head-first —
/// the take-order chain reversed; the tail's next = the old freelist
/// head); the `slab_nid` ≡ 0.
pub(crate) fn __slab_free_with_commit<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    df: DetachedFreelist,
    committed: &mut bool,
) -> Result<(), SlabError> {
    *committed = false;
    let s = state.cache_snapshot(df.cache_id)?;
    if df.chain_len == 0 {
        return Err(SlabError::FreelistEmpty);
    }
    if df.chain_len as usize > MAX_OBJS_PER_SLAB {
        return Err(SlabError::ObjectsOverflow(df.chain_len));
    }
    let (stride, offset) = (s.size, s.offset);
    let base_pfn = df.base_pfn;
    let initial = crate::slabmem::pair_snapshot_mut(model, base_pfn)?;
    let initial_was_full = initial.freelist as i64 as i32 == -1;
    let (initial_inuse, _, _) = crate::slabmem::counters(initial.counters);
    let initial_new_inuse = if initial_inuse < df.cnt() {
        return Err(SlabError::InuseUnderflow(initial_inuse, df.cnt()));
    } else {
        initial_inuse - df.cnt()
    };
    let mut objects = crate::slabmem::objects(model, base_pfn)?;

    // A deferred discard must not fail after the freelist, partial list, or
    // node counters have changed. Check the free-page and continuation before
    // the first mutation; the actual enqueue repeats this validation immediately
    // before writing its own metadata.
    if s.flags & SLAB_TYPESAFE_BY_RCU != 0
        && initial_new_inuse == 0
        && (initial_was_full || crate::slabmem::on_partial(model, base_pfn)?)
        && state.node_lists()[df.cache_id as usize].partial_len() as u32 >= s.min_partial
    {
        crate::slab::preflight_free_page_zone(model, base_pfn)?;
        state.validate_slab_defer_rcu(model, base_pfn)?;
    }

    // An immediate discard has the same ownership boundary: validate the
    // buddy zone and order before the freelist, partial list, or node counters change.
    if s.flags & SLAB_TYPESAFE_BY_RCU == 0
        && initial_new_inuse == 0
        && (initial_was_full || crate::slabmem::on_partial(model, base_pfn)?)
        && state.node_lists()[df.cache_id as usize].partial_len() as u32 >= s.min_partial
    {
        crate::slab::preflight_free_page_zone(model, base_pfn)?;
    }

    // The detached chain's internal links are built once.  The tail link is
    // rebuilt on every cmpxchg attempt because a conflict changes the old
    // freelist head.
    let chain_len = df.chain_len as usize;
    for i in 0..chain_len.saturating_sub(1) {
        let obj = df.chain[chain_len - 1 - i];
        let nxt = df.chain[chain_len - 2 - i];
        crate::slabmem::set_freepointer(model, base_pfn, stride, offset, obj, nxt as i32)?;
    }

    let lists = &mut state.node_lists()[df.cache_id as usize];
    let mut lock_taken = false;
    let mut saved_irq = false;
    let mut was_full = initial_was_full;
    let mut on_node_partial = false;
    let mut new_inuse = initial_new_inuse;

    loop {
        if lock_taken {
            lists.unlock_irqrestore(saved_irq)?;
            lock_taken = false;
        }

        let attempt = (|| {
            let old = crate::slabmem::pair_snapshot_mut(model, base_pfn)?;
            was_full = old.freelist as i64 as i32 == -1;
            let (inuse, old_objects, frozen) = crate::slabmem::counters(old.counters);
            objects = old_objects;
            if inuse < df.cnt() {
                return Err(SlabError::InuseUnderflow(inuse, df.cnt()));
            }
            new_inuse = inuse - df.cnt();
            crate::slabmem::set_freepointer(
                model,
                base_pfn,
                stride,
                offset,
                df.tail(),
                old.freelist as i64 as i32,
            )?;

            if new_inuse == 0 || was_full {
                // The pin acquires the node-list lock inside each retry and
                // releases it at the top of the next attempt on conflict.
                saved_irq = lists.lock_irqsave()?;
                lock_taken = true;
                on_node_partial = crate::slabmem::on_partial(model, base_pfn)?;
            }
            let desired = crate::slabmem::FreelistSnapshot {
                freelist: df.head() as i64 as u64,
                counters: crate::slabmem::pack_counters(new_inuse, objects, frozen),
            };
            match crate::slabmem::compare_exchange_freelist(model, base_pfn, old, desired)? {
                Ok(()) => {
                    *committed = true;
                    Ok(true)
                }
                Err(_) => Ok(false),
            }
        })();
        match attempt {
            Ok(true) => break,
            Ok(false) => continue,
            Err(error) => {
                if lock_taken {
                    if let Err(restore) = lists.unlock_irqrestore(saved_irq) {
                        state.record_restore_error(error);
                        return Err(restore);
                    }
                }
                return Err(error);
            }
        }
    }

    if !lock_taken {
        // The slab was already partial and non-empty → no list manipulation.
        return Ok(());
    }
    if !was_full && !on_node_partial {
        lists.unlock_irqrestore(saved_irq)?;
        return Ok(());
    }

    let slab_empty = new_inuse == 0 && lists.partial_len() as u32 >= s.min_partial;
    let result = (|| {
        if slab_empty {
            if !was_full {
                lists.remove_partial_locked(model, base_pfn)?;
            }
        } else if was_full {
            lists.add_partial_tail_locked(model, base_pfn)?;
        }
        Ok(())
    })();
    let unlock = lists.unlock_irqrestore(saved_irq);
    match (result, unlock) {
        (Ok(()), Ok(())) => {}
        (Err(error), Ok(())) => return Err(error),
        (Ok(()), Err(error)) => return Err(error),
        (Err(original), Err(restore)) => {
            state.record_restore_error(original);
            return Err(restore);
        }
    }
    if slab_empty {
        // `discard_slab` runs after `spin_unlock_irqrestore` in the pin:
        // dec_slabs_node is the first discard effect, followed by free_slab.
        lists.dec_slabs(objects);
        crate::rcu::free_slab_deferred(state, model, df.cache_id, base_pfn)?;
    }
    Ok(())
}

/// `__slab_free` with the existing public interface. The commit flag is
/// internal to grouped-free remainder tracking and is not exposed to callers.
pub fn __slab_free<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    df: DetachedFreelist,
) -> Result<(), SlabError> {
    let mut committed = false;
    __slab_free_with_commit(state, model, df, &mut committed)
}

/// `__slab_try_return_freelist(s, n, slab, head, cnt)`
/// (slub.c:5764-5791) — the optimistic freelist return (the refill
/// leftover).
///
/// The baseline reads one old pair, declines if its freelist is non-NULL,
/// then takes `n->list_lock` and makes ONE freelist update attempt.  A
/// conflict unlocks and returns false; only a successful update is followed
/// by `add_partial(..., ADD_TO_TAIL)`.  In particular, this is not a retry
/// loop and it does not rewrite the detached chain's links.
pub fn __slab_try_return_freelist<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    base_pfn: u64,
    head: i32,
    cnt: u32,
) -> Result<bool, SlabError> {
    state.cache_snapshot(cache_id)?;
    let old = crate::slabmem::pair_snapshot_mut(model, base_pfn)?;
    try_return_freelist_with_snapshot(state, model, cache_id, base_pfn, head, cnt, old)
}

/// Snapshot-form of [`__slab_try_return_freelist`].  The caller supplies the
/// old pair it read; a stale pair produces the pinned conflict result
/// (`false`) without changing the record or partial list.  This is the
/// reusable operation used by the wrapper and by callers that already hold
/// an old snapshot; it is deliberately not a retry loop.
pub fn try_return_freelist_with_snapshot<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    base_pfn: u64,
    head: i32,
    cnt: u32,
    old: crate::slabmem::FreelistSnapshot,
) -> Result<bool, SlabError> {
    state.cache_snapshot(cache_id)?;
    if old.freelist as i64 as i32 != -1 {
        return Ok(false);
    }

    let (inuse, objects, frozen) = crate::slabmem::counters(old.counters);
    if inuse < cnt {
        return Err(SlabError::InuseUnderflow(inuse, cnt));
    }
    let new_inuse = inuse - cnt;
    if head < -1 || (head == -1 && cnt != 0) {
        return Err(SlabError::FreelistEmpty);
    }
    if head >= 0 {
        let idx = head as u32;
        let current_objects = crate::slabmem::objects(model, base_pfn)?;
        if idx >= current_objects || idx as usize >= MAX_OBJS_PER_SLAB {
            return Err(SlabError::ObjectIndexOutOfRange(idx));
        }
    }

    let desired = crate::slabmem::FreelistSnapshot {
        freelist: head as i64 as u64,
        counters: crate::slabmem::pack_counters(new_inuse, objects, frozen),
    };
    let lists = &mut state.node_lists()[cache_id as usize];
    let saved = lists.lock_irqsave()?;
    let result = (|| match crate::slabmem::compare_exchange_freelist(model, base_pfn, old, desired)?
    {
        Ok(()) => {
            lists.add_partial_tail_locked(model, base_pfn)?;
            Ok(true)
        }
        Err(_) => Ok(false),
    })();
    let unlock = lists.unlock_irqrestore(saved);
    match (result, unlock) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error),
        (Err(original), Err(restore)) => {
            state.record_restore_error(original);
            Err(restore)
        }
    }
}

/// Free the remainder of a detached refill chain after the optimistic
/// try-return declines.  The caller has already copied the prefix out of the
/// chain; this helper walks the remaining head-first links, reverses them
/// into [`DetachedFreelist`]'s take order, and transfers the whole remainder
/// to [`__slab_free`].  It is the Rust owner of the fallback at
/// `mm/slub.c:7408-7412`.
pub fn free_refill_remainder<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    base_pfn: u64,
    head: i32,
    count: u32,
) -> Result<(), SlabError> {
    let s = state.cache_snapshot(cache_id)?;
    if count == 0 {
        return Err(SlabError::FreelistEmpty);
    }
    if count as usize > MAX_OBJS_PER_SLAB {
        return Err(SlabError::ObjectsOverflow(count));
    }
    let mut df = DetachedFreelist::NONE;
    df.cache_id = cache_id;
    df.base_pfn = base_pfn;
    df.chain_len = count;
    let mut cur = head;
    for i in 0..count as usize {
        if cur < 0 {
            return Err(SlabError::FreelistEmpty);
        }
        df.chain[count as usize - 1 - i] = cur as u32;
        if i + 1 < count as usize {
            cur = crate::slabmem::get_freepointer(model, base_pfn, s.size, s.offset, cur as u32)?;
        }
    }
    __slab_free(state, model, df)
}

/// Return the detached remainder of a refill chain.
///
/// The boolean result is `true` when the optimistic one-attempt return
/// succeeds and `false` when the pinned tail-walk/`__slab_free` fallback is
/// required.  Keeping the attempt and fallback together gives shared owners
/// the same ownership transition as the live node-refill caller.
pub fn return_refill_remainder<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    base_pfn: u64,
    head: i32,
    count: u32,
) -> Result<bool, SlabError> {
    if __slab_try_return_freelist(state, model, cache_id, base_pfn, head, count)? {
        return Ok(true);
    }
    free_refill_remainder(state, model, cache_id, base_pfn, head, count)?;
    Ok(false)
}

/// Snapshot-form of [`return_refill_remainder`].  The supplied pair is the
/// one read before the single optimistic CAS; a concurrent free therefore
/// takes the fallback instead of being hidden by a retry or a dropped chain.
pub fn return_refill_remainder_with_snapshot<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    base_pfn: u64,
    head: i32,
    count: u32,
    old: crate::slabmem::FreelistSnapshot,
) -> Result<bool, SlabError> {
    if try_return_freelist_with_snapshot(state, model, cache_id, base_pfn, head, count, old)? {
        return Ok(true);
    }
    free_refill_remainder(state, model, cache_id, base_pfn, head, count)?;
    Ok(false)
}

/// `__kmem_cache_free_bulk(s, size, p)` (slub.c:7312-7330) — the
/// internal bulk free (the flush family + the sheaf flush).
///
/// The baseline flow (cited): `!size` → return; the do/while:
/// `size = build_detached_freelist(s, size, p, &df)`; `!df.slab` →
/// continue (the s == NULL kfree large path — dead: s given);
/// `kfence_free(df.freelist)` → continue (dead — kfence off);
/// `__slab_free(df.s, df.slab, df.freelist, df.tail, df.cnt,
/// _RET_IP_)`; `while (likely(size))`.
pub fn __kmem_cache_free_bulk(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    p: &mut [u64],
) -> Result<(), SlabError> {
    validate_bulk_objects(state, model, cache_id, p)?;
    // Reject an invalid existing continuation before the first internal group
    // can commit.  Flush and PCS fallback callers share this ownership boundary.
    crate::rcu::validate_continuations_for_state(state, model)?;
    let mut size = p.len();
    while size != 0 {
        size = free_bulk_group(state, model, cache_id, p, size)?;
    }
    Ok(())
}

fn free_bulk_group(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    p: &mut [u64],
    size: usize,
) -> Result<usize, SlabError> {
    let mut df = DetachedFreelist::NONE;
    let remaining = build_detached_freelist(state, model, cache_id, p, size, &mut df)?;
    __slab_free(state, model, df)?;
    Ok(remaining)
}

/// Grouped free with an explicit uncommitted remainder. The builder reports
/// the suffix on error; the commit flag distinguishes a group that reached the
/// freelist CAS from one that is still owned by the caller.
pub(crate) fn free_bulk_group_with_remainder(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    p: &mut [u64],
    size: usize,
    remaining: &mut usize,
) -> Result<usize, SlabError> {
    let mut df = DetachedFreelist::NONE;
    let next = build_detached_freelist_with_remainder(
        state, model, cache_id, p, size, &mut df, remaining,
    )?;
    let mut committed = false;
    if let Err(error) = __slab_free_with_commit(state, model, df, &mut committed) {
        *remaining = next + if committed { 0 } else { df.chain_len as usize };
        return Err(error);
    }
    *remaining = next;
    Ok(next)
}

/// Bulk free with an explicit uncommitted remainder for the main flush path.
pub(crate) fn __kmem_cache_free_bulk_with_remainder(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    p: &mut [u64],
    remaining: &mut usize,
) -> Result<(), SlabError> {
    // The remainder-aware flush family has the same pre-commit boundary as the
    // public entry: validate existing continuations before changing the sheaf,
    // slab records, or queued ownership.
    crate::rcu::validate_continuations_for_state(state, model)?;
    let mut size = p.len();
    *remaining = size;
    while size != 0 {
        size = free_bulk_group_with_remainder(state, model, cache_id, p, size, remaining)?;
        *remaining = size;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The partial-collection + the partial chain (slub.c:3820-4045).
// ---------------------------------------------------------------------------

/// Validate the free chain that `__refill_objects_node` will detach and copy.
/// This is a read-only model guard for corrupted backing: valid Linux chains
/// have exactly `objects - inuse` links and a NULL terminal link.  It runs while
/// the node lock is held and before the collection move, so rejection cannot
/// strand a detached slab or overwrite the caller's output prefix.
fn preflight_refill_freelist(
    model: &BuddyObjModel<'_>,
    cache: &KmemCache,
    base_pfn: u64,
    snapshot: &crate::slabmem::FreelistSnapshot,
) -> Result<(), SlabError> {
    let (inuse, objects, _) = crate::slabmem::counters(snapshot.counters);
    if inuse > objects {
        return Err(SlabError::InvalidInuse(inuse, objects));
    }
    let count = objects - inuse;
    if count as usize > MAX_OBJS_PER_SLAB {
        return Err(SlabError::ObjectsOverflow(count));
    }
    let mut cur = snapshot.freelist as i64 as i32;
    if count == 0 {
        if cur != -1 {
            return Err(SlabError::ObjectsOverflow(1));
        }
        return Ok(());
    }
    for i in 0..count {
        if cur < 0 {
            return Err(SlabError::FreelistEmpty);
        }
        let idx = cur as u32;
        if idx >= objects || idx as usize >= MAX_OBJS_PER_SLAB {
            return Err(SlabError::ObjectIndexOutOfRange(idx));
        }
        let next = crate::slabmem::get_freepointer(model, base_pfn, cache.size, cache.offset, idx)?;
        if i + 1 == count {
            if next != -1 {
                if next < 0 {
                    return Err(SlabError::FreelistEmpty);
                }
                return Err(SlabError::ObjectsOverflow(count + 1));
            }
        } else {
            cur = next;
        }
    }
    Ok(())
}

/// `struct partial_bulk_context` (slub.c:231-236) — the collection
/// context. The model: the `flags` field (the pfmemalloc_match input —
/// dead: pfmemalloc always matches) dropped; the `slabs` LIST (B4b):
/// the collection chain hangs on the SAME `slab_list` record cells as
/// the partial chain (the pin's `list_bulk_move_tail` moves the links,
/// never copies them — `NodeLists::bulk_move_partial_prefix`), keyed by
/// the two boundary links with the [`crate::slabmem::PARTIAL_NULL`]
/// encoding. No capacity.
#[derive(Clone, Copy, Debug)]
pub struct PartialBulkContext {
    /// `pc->slabs.next` — first collected slab (PARTIAL_NULL = empty).
    pub first: u64,
    /// `pc->slabs.prev` — last collected slab.
    pub last: u64,
    /// The collected count.
    pub len: usize,
    /// The collected free-object total (`total_free`).
    pub total_free: u32,
}

impl PartialBulkContext {
    /// `INIT_LIST_HEAD(&pc->slabs)` (slub.c:3834 — the empty chain).
    pub const fn new() -> Self {
        Self {
            first: crate::slabmem::PARTIAL_NULL,
            last: crate::slabmem::PARTIAL_NULL,
            len: 0,
            total_free: 0,
        }
    }
}

impl Default for PartialBulkContext {
    fn default() -> Self {
        Self::new()
    }
}

/// `get_partial_node_bulk(s, n, pc, allow_spin)` (slub.c:3820-3887) —
/// the partial-list scan + the bulk collection.
///
/// The baseline flow (cited):
/// 1. `!n || !n->nr_partial` → false (the racy check).
/// 2. `INIT_LIST_HEAD(&pc->slabs)`.
/// 3. the scan (`list_for_each_entry_safe` over `n->partial` — HEAD
///    order): `pfmemalloc_match` mismatch → the first/last range flush
///    (DEAD — pfmemalloc always matches, recorded);
///    `slab_free = objects - inuse`;
///    `total_free >= min && total_free + slab_free > max` → break
///    (before collecting); else `clear_node_partial_state` (off the
///    list) + collect + `total_free += slab_free`;
///    `total_free >= max` → break (after collecting).
/// 4. `first` → `list_bulk_move_tail(&pc->slabs, &first->slab_list,
///    &last->slab_list)` (the visited range moves off `n->partial`).
///
/// The model: the visited range = the list PREFIX (HEAD-order scan —
/// the mismatch flush dead → no range resets); the prefix moves onto
/// the `pc` chain whole in the caller-held bulk-prefix operation
/// (the `list_bulk_move_tail` counterpart — the links travel), with
/// the SL_partial clears committed under the same node-lock hold.
pub fn get_partial_node_bulk<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    pc: &mut PartialBulkContext,
    min_objects: u32,
    max_objects: u32,
) -> Result<bool, SlabError> {
    get_partial_node_bulk_with_flags(state, model, cache_id, pc, min_objects, max_objects, true)
}

/// Flags-aware form of [`get_partial_node_bulk`].  The node lock is held
/// across the complete scan, flag updates, and bulk move.  With
/// `allow_spin = false`, a contended lock declines before any list or
/// slab-flag mutation, matching the pin's `spin_trylock_irqsave` leg.
pub fn get_partial_node_bulk_with_flags<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    pc: &mut PartialBulkContext,
    min_objects: u32,
    max_objects: u32,
    allow_spin: bool,
) -> Result<bool, SlabError> {
    get_partial_node_bulk_with_flags_impl(
        state,
        model,
        cache_id,
        pc,
        min_objects,
        max_objects,
        allow_spin,
        None,
    )
}

/// Refill-only collection with the free-chain preflight enabled.  The cache
/// snapshot is supplied by the caller so this does not change the public
/// partial-collection API or its error precedence.
#[allow(clippy::too_many_arguments)]
fn get_partial_node_bulk_for_refill_with_flags<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    pc: &mut PartialBulkContext,
    min_objects: u32,
    max_objects: u32,
    allow_spin: bool,
    cache: &KmemCache,
) -> Result<bool, SlabError> {
    get_partial_node_bulk_with_flags_impl(
        state,
        model,
        cache_id,
        pc,
        min_objects,
        max_objects,
        allow_spin,
        Some(cache),
    )
}

#[allow(clippy::too_many_arguments)]
fn get_partial_node_bulk_with_flags_impl<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    pc: &mut PartialBulkContext,
    min_objects: u32,
    max_objects: u32,
    allow_spin: bool,
    preflight_cache: Option<&KmemCache>,
) -> Result<bool, SlabError> {
    let lists = &mut state.node_lists()[cache_id as usize];
    // 1. the racy gate.  The pin returns before INIT_LIST_HEAD on this
    // exit, so a caller-supplied context remains untouched.
    if lists.partial_len() == 0 {
        return Ok(false);
    }
    // INIT_LIST_HEAD(&pc->slabs) happens before lock acquisition in the
    // pin.  Reset the model bookkeeping on the nonempty and trylock
    // decline paths.
    *pc = PartialBulkContext::new();
    let saved = if allow_spin {
        lists.lock_irqsave()?
    } else {
        match lists.trylock_irqsave() {
            Some(saved) => saved,
            None => return Ok(false),
        }
    };

    let result = (|| {
        // 2./3. Read-only scan under the node lock.  In particular, do
        // not clear SL_partial until the complete prefix and all list
        // boundaries have been validated by the locked move below.
        let mut visits = 0usize;
        let mut cur = lists.partial_head();
        while let Some(pfn) = crate::slabmem::resolve_list_link(model, cur)? {
            // [pfmemalloc_match ≡ true (recorded) — the mismatch flush
            //  (the first/last range resets) dead.]
            // READ_ONCE(slab->counters) is one word in the pin.  Take the
            // same atomic pair snapshot rather than loading objects and
            // inuse in separate transactions.
            let snapshot = crate::slabmem::pair_snapshot(model, pfn)?;
            let (inuse, objects, _) = crate::slabmem::counters(snapshot.counters);
            let slab_free = objects.wrapping_sub(inuse);
            // C's unsigned-int subtraction and addition wrap; preserve
            // that arithmetic at the min/max decision rather than
            // introducing a Rust debug-overflow difference.
            let next_total = pc.total_free.wrapping_add(slab_free);
            // "we have already min and this would get us over the max"
            if pc.total_free >= min_objects && next_total > max_objects {
                break;
            }
            if let Some(cache) = preflight_cache {
                preflight_refill_freelist(model, cache, pfn, &snapshot)?;
            }
            visits += 1;
            pc.total_free = next_total;
            cur = crate::slabmem::list_next(model, pfn)?;
            if pc.total_free >= max_objects {
                break;
            }
        }
        // 4. The list_bulk_move_tail and the scan's SL_partial clears
        // commit together under the lock already held here.
        if visits > 0 {
            lists.bulk_move_partial_prefix_locked(model, pc, visits, true)?;
        }
        Ok(pc.total_free > 0)
    })();

    let unlock = lists.unlock_irqrestore(saved);
    match (result, unlock) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error),
        (Err(original), Err(restore)) => {
            state.record_restore_error(original);
            Err(restore)
        }
    }
}

/// `get_from_partial_node(s, n, gfp_flags, ac)` (slub.c:3890-3949) —
/// the single-object partial take.
///
/// The baseline flow (cited):
/// 1. `!n || !n->nr_partial` → NULL (the racy check).
/// 2. the scan (`list_for_each_entry_safe`): `pfmemalloc_match`
///    mismatch → continue (DEAD — always matches); [SLUB_TINY/debug →
///    `alloc_single_from_partial`: dead]; the single-object take:
///    `old.freelist = slab->freelist`; `new.freelist =
///    get_freepointer(s, old.freelist)`; `new.inuse++`; the cmpxchg
///    (single-threaded → direct — recorded); `object = old.freelist`;
///    `!new.freelist` → `remove_partial(n, slab)` (the slab became
///    FULL); `break` (the loop ALWAYS breaks after the first slab).
///
/// The model: the HEAD slab take (the loop's first iteration); the
/// gfp/ac parameters dropped (the dead branches — recorded); the
/// on-partial ⟹ non-NULL freelist invariant fail-loud.
pub fn get_from_partial_node(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
) -> Result<Option<u64>, SlabError> {
    get_from_partial_node_with_flags(state, model, cache_id, true)
}

/// Flags-aware form of [`get_from_partial_node`].  `allow_spin` selects the
/// pin's blocking versus trylock node-list acquisition leg.
pub fn get_from_partial_node_with_flags(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    allow_spin: bool,
) -> Result<Option<u64>, SlabError> {
    let s = cache_snapshot(state, cache_id)?;
    let lists = &mut state.node_lists[cache_id as usize];
    // 1. the racy gate.
    if lists.partial_len() == 0 {
        return Ok(None);
    }
    let saved = if allow_spin {
        lists.lock_irqsave()?
    } else {
        match lists.trylock_irqsave() {
            Some(saved) => saved,
            None => return Ok(None),
        }
    };

    let result = (|| {
        // 2. the HEAD slab take.  Each conflict gets a fresh snapshot and a
        // newly computed freepointer/counters pair.
        let pfn = lists.partial_at(&*model, 0)?;
        let mut expected = crate::slabmem::pair_snapshot_mut(model, pfn)?;
        let (old_head, new_head) = loop {
            let old_head = expected.freelist as i64 as i32;
            if old_head == -1 {
                return Err(SlabError::FreelistEmpty);
            }
            let new_head =
                crate::slabmem::get_freepointer(model, pfn, s.size, s.offset, old_head as u32)?;
            let (inuse, objects, frozen) = crate::slabmem::counters(expected.counters);
            let desired = crate::slabmem::FreelistSnapshot {
                freelist: new_head as i64 as u64,
                counters: crate::slabmem::pack_counters(inuse + 1, objects, frozen),
            };
            match crate::slabmem::compare_exchange_freelist(model, pfn, expected, desired)? {
                Ok(()) => break (old_head, new_head),
                Err(actual) => expected = actual,
            }
        };
        let object = object_address(pfn, s.size, old_head as u32);
        if new_head == -1 {
            // remove_partial(n, slab) — the slab became full (the
            // clear_node_partial_state pair rides inside).
            lists.remove_partial_locked(model, pfn)?;
        }
        Ok(Some(object))
    })();

    let unlock = lists.unlock_irqrestore(saved);
    match (result, unlock) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error),
        (Err(original), Err(restore)) => {
            state.restore_error.set(Some(original));
            Err(restore)
        }
    }
}

/// `get_from_partial(s, node, flags, ac)` (slub.c:4031-4045) — the
/// node partial search.
///
/// The baseline flow (cited): `searchnode = node == NUMA_NO_NODE ?
/// numa_mem_id() : node`; `object = get_from_partial_node(s, get_node(s,
/// searchnode), flags, ac)`; `object || (node != NUMA_NO_NODE && (flags
/// & __GFP_THISNODE))` → return object; else `get_from_any_partial(s,
/// flags, ac)`.
///
/// The model: `get_from_any_partial` ≡ None single-node (RECORDED —
/// the node-0 partial was already searched by the node attempt; the
/// any-path's `nr_partial > min_partial` condition would imply the
/// node attempt succeeded; the defrag gate
/// `!s->remote_node_defrag_ratio || get_cycles() % 1024 > ratio`
/// returns 0 at ratio 0 — the per-cache default; either way the
/// zonelist walk finds no eligible node beyond the searched one).
pub fn get_from_partial(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    node: i32,
    gfp: u32,
) -> Result<Option<u64>, SlabError> {
    get_from_partial_with_flags(state, model, cache_id, node, gfp, true)
}

/// Flags-aware form of [`get_from_partial`], including the node-list lock
/// acquisition mode from `ac->alloc_flags`.
pub fn get_from_partial_with_flags(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    node: i32,
    gfp: u32,
    allow_spin: bool,
) -> Result<Option<u64>, SlabError> {
    let searchnode = if node == NUMA_NO_NODE {
        NUMA_MEM_ID
    } else {
        node
    };
    check_node(searchnode)?;
    let object = get_from_partial_node_with_flags(state, model, cache_id, allow_spin)?;
    if object.is_some() || (node != NUMA_NO_NODE && (gfp & gfp::GFP_THISNODE) != 0) {
        return Ok(object);
    }
    // get_from_any_partial — single-node equivalence None (recorded).
    Ok(None)
}

// ---------------------------------------------------------------------------
// The refill family (slub.c:2874-2899, 7361-7527).
// ---------------------------------------------------------------------------

/// `refill_sheaf(s, sheaf, gfp)` (slub.c:2874-2899) — the sheaf refill.
///
/// The baseline flow (cited): `to_fill = s->sheaf_capacity -
/// sheaf->size`; `!to_fill` → 0; `filled = refill_objects(s,
/// &sheaf->objects[sheaf->size], gfp, to_fill, to_fill)`;
/// `sheaf->size += filled`; `filled < to_fill` → -ENOMEM; else 0.
///
/// The model: the refill writes into a scratch buffer then copies into
/// the sheaf array (the baseline writes in place — the borrow escape;
/// the observable state identical — recorded). The -ENOMEM → the
/// [`REFILL_ENOMEM`] sentinel (the errno value untracked — the caller
/// tests != 0 — recorded).
pub fn refill_sheaf(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    sheaf_id: u64,
    gfp: u32,
) -> Result<i32, SlabError> {
    let capacity = state.registry.get(cache_id)?.sheaf_capacity;
    let size = state.sheaf_pool.get(sheaf_id)?.size;
    if size > capacity {
        return Err(SlabError::InvalidInuse(size, capacity));
    }
    let to_fill = capacity - size;
    if to_fill as usize > SHEAF_CAP {
        return Err(SlabError::SheafCapacityTooLarge(to_fill));
    }
    if to_fill == 0 {
        return Ok(0);
    }
    let mut buf = [0u64; SHEAF_CAP];
    let filled = refill_objects(
        state,
        model,
        zonelist,
        cache_id,
        &mut buf[..to_fill as usize],
        gfp,
        to_fill,
        to_fill,
    )?;
    {
        let sheaf = state.sheaf_pool.get_mut(sheaf_id)?;
        sheaf.objects[size as usize..size as usize + filled as usize]
            .copy_from_slice(&buf[..filled as usize]);
        sheaf.size += filled;
    }
    if filled < to_fill {
        return Ok(REFILL_ENOMEM);
    }
    Ok(0)
}

/// `__refill_objects_node(s, p, gfp, min, max, n, allow_spin)`
/// (slub.c:7361-7430) — the node refill.
///
/// The baseline flow (cited):
/// 1. `pc.flags = gfp; pc.min_objects = min; pc.max_objects = max`;
///    `!get_partial_node_bulk(s, n, &pc, allow_spin)` → 0.
/// 2. the collection loop (`list_for_each_entry_safe` over
///    `pc.slabs`): `list_del`; `object = get_freelist_nofreeze(s,
///    slab, &count)` (the WHOLE-chain detach — c.1 `freelist_detach`);
///    the copy loop `while (count && refilled < max)`: `p[refilled] =
///    object; object = get_freepointer(s, object)` (FIFO from the chain
///    head — the sheaf pops LIFO from the tail); `maybe_wipe_obj_
///    freeptr` (init_on_free off → no-op, recorded).
/// 3. the leftover (`count`): `__slab_try_return_freelist(s, n, slab,
///    head, count)` → true → `break` (the slab back on partial TAIL);
///    false → the tail walk + `__slab_free` (the conflict fallback, which
///    preserves the remaining chain and ownership).
/// 4. `refilled >= max` → break.
/// 5. the splice tail: `!list_empty(&pc.slabs)` → the lock +
///    `set_node_partial_state` for each + `list_splice_tail(&pc.slabs,
///    &n->partial)` (the remaining collection back on partial TAIL).
pub fn __refill_objects_node<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    p: &mut [u64],
    min_objects: u32,
    max_objects: u32,
) -> Result<u32, SlabError> {
    __refill_objects_node_with_flags(state, model, cache_id, p, min_objects, max_objects, true)
}

/// Flags-aware form of [`__refill_objects_node`], including the pin's
/// `allow_spin` node-list acquisition mode.  The ordinary refill wrapper
/// above selects the blocking form used by `refill_objects`.
pub fn __refill_objects_node_with_flags<S: SlabFreeState + ?Sized>(
    state: &mut S,
    model: &mut BuddyObjModel<'_>,
    cache_id: u32,
    p: &mut [u64],
    min_objects: u32,
    max_objects: u32,
    allow_spin: bool,
) -> Result<u32, SlabError> {
    let s = state.cache_snapshot(cache_id)?;
    if max_objects as usize > p.len() {
        return Err(SlabError::OutputBufferTooSmall(p.len(), max_objects));
    }
    let mut pc = PartialBulkContext::new();
    // 1. the collection.
    if !get_partial_node_bulk_for_refill_with_flags(
        state,
        model,
        cache_id,
        &mut pc,
        min_objects,
        max_objects,
        allow_spin,
        &s,
    )? {
        return Ok(0);
    }
    // 2./3./4. the collection loop (`list_for_each_entry_safe` over
    //    the `pc` chain — B4b: the links travel, the cursor steps
    //    before the pin's `list_del` poison lands).
    let mut refilled = 0u32;
    let mut cur = pc.first;
    while let Some(pfn) = crate::slabmem::resolve_list_link(model, cur)? {
        let next = crate::slabmem::list_next(model, pfn)?;
        cur = next;
        pc.first = next;
        pc.len -= 1;
        // list_del(&slab->slab_list) — consumed from the collection
        // (the list.h poison; a re-add through
        // __slab_try_return_freelist writes FRESH links over it).
        crate::slabmem::set_list_next(model, pfn, buddy::LIST_POISON1)?;
        crate::slabmem::set_list_prev(model, pfn, buddy::LIST_POISON2)?;
        // get_freelist_nofreeze — the whole-chain detach (c.1).
        let (head, count) = crate::slabmem::freelist_detach(model, pfn)?;
        let mut head = head;
        let mut count = count;
        while count != 0 && refilled < max_objects {
            p[refilled as usize] = object_address(pfn, s.size, head as u32);
            head = crate::slabmem::get_freepointer(model, pfn, s.size, s.offset, head as u32)?;
            refilled += 1;
            count -= 1;
        }
        if count != 0 {
            // The leftover chain is still linked: the detach cleared only
            // the slab head and inuse.  The combined operation makes the
            // same single optimistic attempt, then transfers the complete
            // remainder through the pinned fallback when that attempt fails.
            if return_refill_remainder(state, model, cache_id, pfn, head, count)? {
                break;
            }
        }
        if refilled >= max_objects {
            break;
        }
    }
    // 5. the splice tail: the remaining collection chain back on the
    //    partial TAIL (set_node_partial_state per slab + the
    //    list_splice_tail boundary relink — one lock hold inside).
    let lists = &mut state.node_lists()[cache_id as usize];
    lists.splice_partial_tail(model, &mut pc)?;
    Ok(refilled)
}

/// `refill_objects(s, p, gfp, min, max)` (slub.c:7494-7527) — the
/// refill wrapper.
///
/// The baseline flow (cited):
/// 1. `local_node = numa_mem_id()` (≡ 0); `refilled =
///    __refill_objects_node(s, p, gfp, min, max, get_node(s, local_node),
///    true)`.
/// 2. `refilled >= min` → return.
/// 3. `refilled += __refill_objects_any(...)` — single-node ≡ 0
///    (RECORDED: the min == max collection discipline → the node
///    attempt left `nr_partial` 0 when it underfills — the any-path's
///    `nr_partial <= min_partial → continue` skips; the defrag gate;
///    recorded at the refill_sheaf call sites — min == max always in
///    the slice).
/// 4. the `new_slab:` loop: `slab = new_slab(s, gfp, SLAB_ALLOC_DEFAULT,
///    local_node)`; `!slab` → out; `refilled += alloc_from_new_slab(s,
///    slab, p + refilled, max - refilled, true)`; `refilled < min` →
///    retry.
#[allow(clippy::too_many_arguments)]
pub fn refill_objects(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    p: &mut [u64],
    gfp: u32,
    min_objects: u32,
    max_objects: u32,
) -> Result<u32, SlabError> {
    let s = cache_snapshot(state, cache_id)?;
    let local_node = NUMA_MEM_ID;
    // 1. the node attempt.
    let mut refilled = __refill_objects_node(state, model, cache_id, p, min_objects, max_objects)?;
    if refilled >= min_objects {
        return Ok(refilled);
    }
    // [3. __refill_objects_any — single-node ≡ 0 (recorded).]
    // 4. the new_slab loop.
    loop {
        match new_slab(
            state,
            model,
            zonelist,
            cache_id,
            gfp,
            SLAB_ALLOC_DEFAULT,
            local_node,
        )? {
            None => break,
            Some(slab) => {
                let taken = alloc_from_new_slab(
                    model,
                    &mut state.node_lists[cache_id as usize],
                    &s,
                    slab.base_pfn,
                    &mut p[refilled as usize..],
                    max_objects - refilled,
                )?;
                refilled += taken;
                // The baseline's `if (refilled < min) goto new_slab` —
                // the success fall-through to `out:` (the M-B.13c.4
                // in-session catch: the loop ran without the success
                // exit — the first underfill-refill exercised it — the
                // extra-slab drain + the buddy exhaustion).
                if refilled >= min_objects {
                    break;
                }
            }
        }
    }
    Ok(refilled)
}

// ---------------------------------------------------------------------------
// The alloc path (slub.c:4720-5040).
// ---------------------------------------------------------------------------

/// `alloc_from_pcs(s, gfp, alloc_flags, node)` (slub.c:4833-4881) —
/// the sheaf fast path.
///
/// The baseline flow (cited):
/// 1. `node_requested = IS_ENABLED(CONFIG_NUMA) && node !=
///    NUMA_NO_NODE`; `node_requested && node != numa_mem_id()` → NULL
///    (the ALLOC_NODE_MISMATCH stat — dead).
/// 2. the `local_trylock` (single-threaded → always succeeds —
///    recorded).
/// 3. `pcs->main->size == 0` → `__pcs_replace_empty_main`; the failure
///    → NULL.
/// 4. `object = pcs->main->objects[pcs->main->size - 1]` (the LIFO
///    pop).
/// 5. [the node verification (node_requested): `page_to_nid(virt_to_
///    page(object)) != node` → mismatch — single-node ≡ passes
///    (recorded).]
/// 6. `pcs->main->size--`; the lock release; [stat(ALLOC_FASTPATH) —
///    dead].
pub fn alloc_from_pcs(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    alloc_flags: u32,
    node: i32,
) -> Result<Option<u64>, SlabError> {
    // 1. the node boundary.
    let node_requested = node != NUMA_NO_NODE;
    if node_requested && node != NUMA_MEM_ID {
        return Ok(None);
    }
    // The `local_trylock`: contention declines the fast path.
    if !state.sheaf_trylock(cache_id) {
        return Ok(None);
    }
    // Convention: the locked body returns `Ok(None)` only when
    // `__pcs_replace_empty_main` released the lock; `Ok(Some)` and
    // `Err` leave it held for the caller to release.
    let result = alloc_from_pcs_locked(state, model, zonelist, cache_id, gfp, alloc_flags);
    match result {
        Ok(Some(obj)) => {
            state.sheaf_unlock(cache_id)?;
            Ok(Some(obj))
        }
        Ok(None) => Ok(None),
        Err(e) => {
            let _ = state.sheaf_unlock(cache_id);
            Err(e)
        }
    }
}

fn alloc_from_pcs_locked(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    alloc_flags: u32,
) -> Result<Option<u64>, SlabError> {
    // 2./3. the main-sheaf gate + the replace (the CURRENT cpu).
    let main = state.cache_sheaves[cache_id as usize].percpu[state.current_cpu].main;
    if main == SHEAF_NONE {
        // The init discipline guard (the c.4 chain calls
        //  init_percpu_sheaves before the first alloc — fail-loud).
        return Err(SlabError::SheafIdInvalid(SHEAF_NONE));
    }
    // The bootstrap sheaf (slub.c:7817-7830 — "Bootstrap sheaf has zero
    //  size so fast-path allocation fails"): the size-0 special case —
    //  the replace_empty_main's cache_has_sheaves gate backs off (the
    //  capacity-0 caches) → the slow path.
    let main_size = if main == SHEAF_BOOTSTRAP {
        0
    } else {
        state.sheaf_pool.get(main)?.size
    };
    let cpu = state.current_cpu;
    if main_size == 0
        && __pcs_replace_empty_main(
            state,
            model,
            zonelist,
            cache_id,
            cpu as u32,
            gfp,
            alloc_flags,
        )?
        .is_none()
    {
        return Ok(None); // The helper released the lock.
    }
    // 4. the LIFO pop (the main RE-READ — the replace may have swapped
    //    pcs->main).
    let main = state.cache_sheaves[cache_id as usize].percpu[state.current_cpu].main;
    let object = {
        let sheaf = state.sheaf_pool.get(main)?;
        if sheaf.size == 0 {
            // The invariant: the replace succeeded → size > 0
            //  (fail-loud).
            return Err(SlabError::SheafIdInvalid(main));
        }
        sheaf.objects[(sheaf.size - 1) as usize]
    };
    // [5. the node verification — single-node ≡ passes (recorded).]
    state.sheaf_pool.get_mut(main)?.size -= 1;
    Ok(Some(object))
}

/// Install a refilled empty sheaf after the replacement lock is reacquired.
///
/// The caller holds the per-CPU sheaf lock.  The main and spare IDs are read
/// again here: another owner may have changed them during the unlocked
/// allocation/refill window.  `full` is the newly refilled sheaf.
pub fn install_empty_sheaf_after_relock(
    state: &mut SlubState,
    cache_id: u32,
    cpu: usize,
    full: u64,
) -> Result<Option<()>, SlabError> {
    let main = state.cache_sheaves[cache_id as usize].percpu[cpu].main;
    let main_size = state.sheaf_pool.get(main)?.size;
    if main_size == 0 {
        let pcs = &mut state.cache_sheaves[cache_id as usize].percpu[cpu];
        if pcs.spare == SHEAF_NONE {
            pcs.spare = main;
        } else {
            state.barns[cache_id as usize].put_empty_sheaf(main)?;
        }
        pcs.main = full;
        return Ok(Some(()));
    }

    let pcs = &mut state.cache_sheaves[cache_id as usize].percpu[cpu];
    if pcs.spare == SHEAF_NONE {
        pcs.spare = full;
        return Ok(Some(()));
    }
    if state.sheaf_pool.get(pcs.spare)?.size == 0 {
        let spare = pcs.spare;
        state.barns[cache_id as usize].put_empty_sheaf(spare)?;
        pcs.spare = full;
        return Ok(Some(()));
    }
    state.barns[cache_id as usize].put_full_sheaf(full)?;
    Ok(Some(()))
}

/// `__pcs_replace_empty_main(s, pcs, gfp, alloc_flags)`
/// (slub.c:4720-4832) — the empty-main replacement.
///
/// Lock convention (the caller holds the sheaf lock on entry):
/// `Ok(Some(()))` means the lock is still held; `Ok(None)` means
/// the helper released it (back-off unlock, `!allow_spin`,
/// alloc/refill failure, or relock failure after `barn_put`).
/// The caller must not unlock again on `None`. The relock-failure
/// return diverges from upstream's return-`pcs`-then-unlock, which
/// would release an unheld lock; the model declines instead.
/// 1. `!cache_has_sheaves(s)` (the bootstrap/debug back off) → unlock +
///    NULL.
/// 2. `pcs->spare && pcs->spare->size > 0` → swap(main, spare) + return
///    pcs.
/// 3. `barn = get_barn(s)`; `!barn` → unlock + NULL (the barn NULL
///    until the c.4 bootstrap — the model: the `allocated` flag).
/// 4. `full = barn_replace_empty_sheaf(barn, pcs->main, allow_spin)`;
///    `full` → `pcs->main = full` + return pcs.
/// 5. BARN_GET_FAIL: `allow_spin` → `empty = pcs->spare` (take, spare =
///    NULL), else `empty = barn_get_empty_sheaf(barn, true)`.
/// 6. unlock; `!allow_spin` → NULL.
/// 7. `!empty` → `empty = alloc_empty_sheaf(s, gfp, alloc_flags)`; the
///    failure → NULL.
/// 8. `refill_sheaf(s, empty, gfp | __GFP_NOMEMALLOC | __GFP_NOWARN)`;
///    the failure → `sheaf_flush_unused` + `free_empty_sheaf` + NULL
///    (RECORDED reachability: fires only when `new_slab` fails — the
///    buddy exhaustion — outside the golden window; modeled faithfully
///    anyway).
/// 9. `full = empty; empty = NULL`.
/// 10. relock; failure → `barn_put`. A successful relock resolves the
///     current CPU again before the install.
/// 11. the install helper re-reads `pcs->main` and `pcs->spare` after
///     the relock. Both size branches are live when another owner fills
///     or changes the record during the unlocked window; the serialized
///     regression covers them without claiming live SMP execution.
pub fn __pcs_replace_empty_main(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    cpu: u32,
    gfp: u32,
    alloc_flags: u32,
) -> Result<Option<()>, SlabError> {
    let s = cache_snapshot(state, cache_id)?;
    let cpu_idx = cpu as usize;

    // 1. the bootstrap/debug back off: unlock + NULL (the caller
    //    must not unlock again — see the lock convention above).
    if s.sheaf_capacity == 0 {
        state.sheaf_unlock(cache_id)?;
        return Ok(None);
    }

    // 2. the spare swap.
    let (main0, spare0) = {
        let pcs = &state.cache_sheaves[cache_id as usize].percpu[cpu_idx];
        (pcs.main, pcs.spare)
    };
    if spare0 != SHEAF_NONE && state.sheaf_pool.get(spare0)?.size > 0 {
        state.cache_sheaves[cache_id as usize].percpu[cpu_idx].main = spare0;
        state.cache_sheaves[cache_id as usize].percpu[cpu_idx].spare = main0;
        return Ok(Some(()));
    }

    // 3. get_barn (the NULL-until-bootstrap back off): unlock + NULL.
    if !state.barns[cache_id as usize].allocated {
        state.sheaf_unlock(cache_id)?;
        return Ok(None);
    }

    let allow_spin = alloc_flags_allow_spinning(alloc_flags);

    // 4. barn_replace_empty_sheaf(barn, pcs->main, allow_spin).
    let full = state.barns[cache_id as usize].replace_empty_sheaf(main0, allow_spin)?;
    if let Some(full) = full {
        state.cache_sheaves[cache_id as usize].percpu[cpu_idx].main = full;
        return Ok(Some(()));
    }

    // 5. BARN_GET_FAIL: the empty acquisition.
    let mut empty = SHEAF_NONE;
    if allow_spin {
        if spare0 != SHEAF_NONE {
            empty = spare0;
            state.cache_sheaves[cache_id as usize].percpu[cpu_idx].spare = SHEAF_NONE;
        } else {
            empty = state.barns[cache_id as usize]
                .get_empty_sheaf(true)?
                .unwrap_or(SHEAF_NONE);
        }
    }

    // 6. unlock before the sleeping work; !allow_spin → NULL.
    state.sheaf_unlock(cache_id)?;
    if !allow_spin {
        return Ok(None);
    }

    // 7. the empty sheaf allocation.
    if empty == SHEAF_NONE {
        match alloc_empty_sheaf(state, model, zonelist, cache_id, gfp, alloc_flags)? {
            Some(id) => empty = id,
            None => return Ok(None),
        }
    }

    // 8. refill_sheaf(empty, gfp | __GFP_NOMEMALLOC | __GFP_NOWARN).
    if refill_sheaf(
        state,
        model,
        zonelist,
        cache_id,
        empty,
        gfp | gfp::GFP_NOMEMALLOC | gfp::GFP_NOWARN,
    )? != 0
    {
        // The failure: flush + free (the recorded reachability).
        sheaf_flush_unused(state, model, cache_id, empty)?;
        free_empty_sheaf(state, model, zonelist, empty)?;
        return Ok(None);
    }

    // 9./10./11. the install: relock first. Relock failure
    //    (contended during the unlocked window) takes the barn_put
    //    path and returns None with the lock NOT held — the model
    //    diverges from upstream's return-pcs-then-unlock here so
    //    the lock is never released twice.
    if !state.sheaf_trylock(cache_id) {
        state.barns[cache_id as usize].put_full_sheaf(empty)?;
        return Ok(None);
    }
    // `this_cpu_ptr` is resolved again after the relock; migration during
    // the unlocked window selects the new per-CPU record.
    let relock_cpu = state.current_cpu;
    install_empty_sheaf_after_relock(state, cache_id, relock_cpu, empty)
}

/// `new_slab(s, flags, alloc_flags, node)` (slub.c:3509-3519) — the
/// slab allocation wrapper.
///
/// The baseline flow (cited):
/// 1. `flags & GFP_SLAB_BUG_MASK` → `kmalloc_fix_flags(flags)` (the
///    strip + the warning + the dump_stack — the slice's callers never
///    pass DMA32/HIGHMEM → the model FAILS LOUD — recorded).
/// 2. `WARN_ON_ONCE(s->ctor && (flags & __GFP_ZERO))` — ctor None
///    (recorded dead).
/// 3. `flags &= GFP_RECLAIM_MASK | GFP_CONSTRAINT_MASK` (the zone/
///    COMP/ZERO bits dropped — the summary decision).
/// 4. `allocate_slab(s, flags, alloc_flags, node)` (c.1).
pub fn new_slab(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    alloc_flags: u32,
    node: i32,
) -> Result<Option<SlabAlloc>, SlabError> {
    check_node(node)?;
    // 1. the bug mask (the fail-loud boundary).
    if gfp & GFP_SLAB_BUG_MASK != 0 {
        return Err(SlabError::SlabBugFlags(gfp));
    }
    // [2. the ctor WARN — dead (ctor None — recorded).]
    // 3. the mask.
    let flags = gfp & (GFP_RECLAIM_MASK | GFP_CONSTRAINT_MASK);
    // 4. allocate_slab (c.1 — the gfp_allowed_mask from the state).
    let s = cache_snapshot(state, cache_id)?;
    allocate_slab(
        model,
        &mut state.vmstat,
        cache_id,
        &s,
        flags,
        state.gfp_allowed_mask,
        alloc_flags,
        node,
        zonelist,
    )
}

/// `___slab_alloc(s, gfpflags, node, ac)` (slub.c:4539-4608) — the
/// slow-path alloc.
///
/// The baseline flow (cited):
/// 1. `allow_spin = alloc_flags_allow_spinning(ac->alloc_flags)`;
///    `try_thisnode = true`; [stat(ALLOC_SLOWPATH) — dead].
/// 2. `new_objects:` — the trynode composition: `node != NUMA_NO_NODE
///    && !(gfp & __GFP_THISNODE) && try_thisnode` → `trynode_flags &=
///    GFP_NOWAIT | __GFP_NOMEMALLOC | __GFP_ACCOUNT; trynode_flags |=
///    __GFP_NOWARN | __GFP_THISNODE` (the slice's callers:
///    NUMA_NO_NODE → the branch dead; modeled faithfully).
/// 3. `object = get_from_partial(s, node, trynode_flags, ac)`; the
///    object → `success` ([set_track — STORE_USER dead]).
/// 4. `slab = new_slab(s, trynode_flags, ac->alloc_flags, node)`;
///    `!slab` → the trynode retry (`try_thisnode = false`) or
///    `slab_out_of_memory` + NULL [RECORDED: the OOM handler's printk
///    dump side effects out of model scope; unreachable in the golden
///    window — the allocation-state outcome (None) faithful].
/// 5. [SLUB_TINY/debug → `alloc_single_from_new_slab`: dead] else
///    `alloc_from_new_slab(s, slab, &object, 1, allow_spin)` → the
///    object → return; the failure (the trylock-discard — dead
///    single-threaded) → `allow_spin` → retry `new_objects`; else NULL
///    (the endless-loop prevention).
pub fn ___slab_alloc(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    node: i32,
    ac: SlabAllocContext,
) -> Result<Option<u64>, SlabError> {
    check_node(node)?;
    let s = cache_snapshot(state, cache_id)?;
    let allow_spin = alloc_flags_allow_spinning(ac.alloc_flags);
    let mut try_thisnode = true;

    'new_objects: loop {
        // 2. the trynode composition.
        let mut trynode_flags = gfp;
        if node != NUMA_NO_NODE && (gfp & gfp::GFP_THISNODE) == 0 && try_thisnode {
            trynode_flags &= GFP_NOWAIT | gfp::GFP_NOMEMALLOC | gfp::GFP_ACCOUNT;
            trynode_flags |= gfp::GFP_NOWARN | gfp::GFP_THISNODE;
        }
        // 3. the partial search.
        if let Some(object) =
            get_from_partial_with_flags(state, model, cache_id, node, trynode_flags, allow_spin)?
        {
            return Ok(Some(object));
        }
        // 4. the new slab.
        match new_slab(
            state,
            model,
            zonelist,
            cache_id,
            trynode_flags,
            ac.alloc_flags,
            node,
        )? {
            None => {
                if node != NUMA_NO_NODE && (gfp & gfp::GFP_THISNODE) == 0 && try_thisnode {
                    try_thisnode = false;
                    continue 'new_objects;
                }
                // [slab_out_of_memory — recorded (the OOM dump side
                //  effects out of model scope; unreachable in the
                //  golden window).]
                return Ok(None);
            }
            Some(slab) => {
                // 5. the count-1 take.
                let mut out = [0u64; 1];
                let taken = alloc_from_new_slab(
                    model,
                    &mut state.node_lists[cache_id as usize],
                    &s,
                    slab.base_pfn,
                    &mut out,
                    1,
                )?;
                if taken > 0 {
                    return Ok(Some(out[0]));
                }
                // [The trylock-discard path — dead single-threaded
                //  (recorded).]
                if allow_spin {
                    continue 'new_objects;
                }
                // The endless-loop prevention.
                return Ok(None);
            }
        }
    }
}

/// `apply_strict_numa_policy(node)` (slub.c:4611-4637) — ≡ node
/// (RECORDED: the `strict_numa` static branch off — no `numa=strict`
/// on the golden cmdline; `current->mempolicy` NULL at boot → the node
/// unchanged).
///
/// `slab_alloc_node(s, gfpflags, node, ac)` (slub.c:4975-5003) — the
/// alloc entry.
///
/// The baseline flow (cited):
/// 1. `s = slab_pre_alloc_hook(s, gfpflags)` — `flags &=
///    gfp_allowed_mask`; `might_alloc` (the debug — off);
///    `should_failslab` (FAILSLAB off) → s (the NULL → the early
///    return — dead).
/// 2. [kfence_alloc — off (recorded).]
/// 3. `node = apply_strict_numa_policy(node)` (≡ node — recorded).
/// 4. `object = alloc_from_pcs(s, gfpflags, ac->alloc_flags, node)`;
///    `!object` → `object = ___slab_alloc(s, gfpflags, node, ac)`.
/// 5. [maybe_wipe_obj_freeptr — init_on_free off → no-op (recorded).]
/// 6. `slab_post_alloc_hook(s, gfpflags, 1, &object, ac)` — `init =
///    slab_want_init_on_alloc(flags, s)` = `flags & __GFP_ZERO`
///    (INIT_ON_ALLOC_DEFAULT_ON unset — slab.h:903-913); `zero_size =
///    s->object_size` (the `slub_debug_orig_size` narrowing false);
///    [the kasan_init adjustment — KASAN off]; the loop: [kasan —
///    dead]; `init && p[i]` → `memset(p[i], 0, zero_size)`; [the
///    kmemleak/kmsan/alloc_tagging hooks — dead]; the memcg post hook
///    → true (MEMCG off).
///
/// The memset boundary (RECORDED): the object memory is OUT of the
/// model's scope (the pfn-level model — the object memory belongs to
/// the payload/buddy world; the consumers materialize it — M-B.13f).
/// The model computes the zeroing DECISION (the init flag + the
/// zero_size) and records it; the differential compares the allocation
/// STATE, not the object contents.
pub fn slab_alloc_node(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    node: i32,
    ac: SlabAllocContext,
) -> Result<Option<u64>, SlabError> {
    // 1. slab_pre_alloc_hook.
    let gfp = gfp & state.gfp_allowed_mask;
    // [2. kfence_alloc — off (recorded). 3. apply_strict_numa_policy
    //  ≡ node (recorded).]
    // 4. the fast path + the slow path.
    let mut object = alloc_from_pcs(state, model, zonelist, cache_id, gfp, ac.alloc_flags, node)?;
    if object.is_none() {
        object = ___slab_alloc(state, model, zonelist, cache_id, gfp, node, ac)?;
    }
    // [5. maybe_wipe_obj_freeptr — no-op (recorded).]
    // 6. slab_post_alloc_hook — the zeroing decision (the object-memory
    //    boundary recorded).
    let _zero_init = (gfp & gfp::GFP_ZERO) != 0;
    let _zero_size = state.registry.get(cache_id)?.object_size;
    Ok(object)
}

/// `kmem_cache_alloc(s, gfpflags)` (slub.c:5005-5019 — the
/// `kmem_cache_alloc_noprof` entry).
///
/// The baseline flow (cited): `ac = {caller_addr = _RET_IP_, orig_size
/// = s->object_size, alloc_flags = SLAB_ALLOC_DEFAULT}`;
/// `ret = slab_alloc_node(s, gfpflags, NUMA_NO_NODE, &ac)`; [trace —
/// dead].
pub fn kmem_cache_alloc(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
) -> Result<Option<u64>, SlabError> {
    let s = cache_snapshot(state, cache_id)?;
    let ac = SlabAllocContext {
        orig_size: s.object_size,
        alloc_flags: SLAB_ALLOC_DEFAULT,
    };
    slab_alloc_node(state, model, zonelist, cache_id, gfp, NUMA_NO_NODE, ac)
}

// ---------------------------------------------------------------------------
// The BULK alloc family (M-B.13f.4a — design §3.16; slub.c:4886-4962,
// 7530-7561, 7580-7641).
// ---------------------------------------------------------------------------

/// `alloc_from_pcs_bulk(s, size, p)` (slub.c:4886-4962) — the bulk
/// sheaf alloc fast path (the `alloc_from_pcs` counterpart for the
/// batch path: no `__pcs_replace_empty_main` — the spare/barn exchange
/// only; the failure returns the partial count → the caller's
/// [`__kmem_cache_alloc_bulk`] fallback).
///
/// The baseline flow (cited):
/// 1. the `local_trylock` (single-threaded → always succeeds —
///    recorded); `pcs = this_cpu_ptr` (the BSP — recorded).
/// 2. `pcs->main->size == 0` (the bootstrap sentinel → size 0 — the
///    c.2 convention): (a) `!cache_has_sheaves(s)` → return allocated
///    (the `sheaf_capacity == 0` gate); (b) `pcs->spare &&
///    pcs->spare->size > 0` → swap(main, spare) → do_alloc; (c)
///    `barn = get_barn(s)`; `!barn` → return allocated (the c.4
///    barn-allocated discipline); (d) `full = barn_replace_empty_
///    sheaf(barn, pcs->main, true)`; `full` → [stat(BARN_GET) — dead]
///    `pcs->main = full` → do_alloc; else [stat(BARN_GET_FAIL) — dead]
///    → return allocated.
/// 3. do_alloc: `batch = min(size, main->size)`; `main->size -=
///    batch`; the LIFO tail take (`objects[main->size..]` pre-decrement
///    — the mirror: the tail batch at the new size); [the lock release
///    + stat(ALLOC_FASTPATH) — dead]; `allocated += batch`.
/// 4. `batch < size` → `p += batch; size -= batch; goto next_batch`;
///    else return allocated.
pub fn alloc_from_pcs_bulk(
    state: &mut SlubState,
    cache_id: u32,
    p: &mut [u64],
) -> Result<u32, SlabError> {
    let mut allocated = 0usize;
    let mut off = 0usize;
    let mut remaining = p.len();

    // next_batch loop: the `local_trylock` is taken per batch
    // (upstream: `goto next_batch` re-acquires); contention
    // returns what was allocated so far.
    loop {
        if !state.sheaf_trylock(cache_id) {
            return Ok(allocated as u32);
        }
        let result = alloc_from_pcs_bulk_batch(state, cache_id, p, &mut off, &mut remaining);
        state.sheaf_unlock(cache_id)?;
        match result? {
            BulkBatch::Taken => {}
            BulkBatch::Exhausted => return Ok(allocated as u32),
        }
        allocated = p.len() - remaining;
        if remaining == 0 {
            return Ok(allocated as u32);
        }
    }
}

/// One `next_batch` iteration under the sheaf lock: returns
/// `Taken` (a batch was copied into `p[off..]`, `off`/`remaining`
/// advanced) or `Exhausted` (gate/barn failure → return so far).
enum BulkBatch {
    Taken,
    Exhausted,
}

fn alloc_from_pcs_bulk_batch(
    state: &mut SlubState,
    cache_id: u32,
    p: &mut [u64],
    off: &mut usize,
    remaining: &mut usize,
) -> Result<BulkBatch, SlabError> {
    let s = cache_snapshot(state, cache_id)?;
    // 1. the current-cpu pcs.
    let main0 = state.cache_sheaves[cache_id as usize].percpu[state.current_cpu].main;
    if main0 == SHEAF_NONE {
        return Err(SlabError::SheafIdInvalid(SHEAF_NONE));
    }
    let main_size0 = if main0 == SHEAF_BOOTSTRAP {
        0
    } else {
        state.sheaf_pool.get(main0)?.size
    };

    if main_size0 == 0 {
        // 2a. the cache_has_sheaves gate.
        if s.sheaf_capacity == 0 {
            return Ok(BulkBatch::Exhausted);
        }
        // 2b. the spare swap.
        let spare0 = state.cache_sheaves[cache_id as usize].percpu[state.current_cpu].spare;
        if spare0 != SHEAF_NONE && state.sheaf_pool.get(spare0)?.size > 0 {
            let pcs = &mut state.cache_sheaves[cache_id as usize].percpu[state.current_cpu];
            core::mem::swap(&mut pcs.main, &mut pcs.spare);
            // goto do_alloc.
        } else {
            // 2c. get_barn — the NULL-until-c.4 back off.
            if !state.barns[cache_id as usize].allocated {
                return Ok(BulkBatch::Exhausted);
            }
            // 2d. barn_replace_empty_sheaf(barn, pcs->main, true).
            match state.barns[cache_id as usize].replace_empty_sheaf(main0, true)? {
                Some(full) => {
                    state.cache_sheaves[cache_id as usize].percpu[state.current_cpu].main = full;
                    // [stat(BARN_GET) — dead.]
                }
                None => {
                    // [stat(BARN_GET_FAIL) — dead.]
                    return Ok(BulkBatch::Exhausted);
                }
            }
        }
    }

    // 3. do_alloc: the batch take (the main RE-READ — the swap may
    //    have changed pcs->main).
    let main = state.cache_sheaves[cache_id as usize].percpu[state.current_cpu].main;
    if main == SHEAF_BOOTSTRAP {
        // The sentinel — no pool slot; the baseline's bootstrap
        // sheaf is zero-size (batch 0 → next_batch → the replace
        // path). The post-init corpus never reaches do_alloc with a
        // bootstrap main (init_percpu_sheaves — c.4). FAIL LOUD.
        return Err(SlabError::SheafIdInvalid(SHEAF_BOOTSTRAP));
    }
    let main_size = state.sheaf_pool.get(main)?.size as usize;
    let batch = core::cmp::min(*remaining, main_size);
    {
        let sheaf = state.sheaf_pool.get_mut(main)?;
        if (sheaf.size as usize) < batch {
            // The invariant: batch = min(remaining, main->size)
            // (fail-loud — a model violation).
            let object_index = u32::try_from(main).map_err(|_| SlabError::SheafIdInvalid(main))?;
            return Err(SlabError::ObjectIndexOutOfRange(object_index));
        }
        let src = sheaf.size as usize - batch;
        // The memcpy counterpart (the LIFO tail take).
        p[*off..*off + batch].copy_from_slice(&sheaf.objects[src..src + batch]);
        sheaf.size -= batch as u32;
    }
    // [stat(ALLOC_FASTPATH) — dead.]
    *off += batch;
    *remaining -= batch;
    Ok(BulkBatch::Taken)
}

/// `__kmem_cache_alloc_bulk(s, flags, size, p)` (slub.c:7530-7561) —
/// the bulk alloc slow path.
///
/// The baseline flow (cited):
/// 1. `IS_ENABLED(CONFIG_SLUB_TINY) || kmem_cache_debug(s)` → the
///    per-object `___slab_alloc` loop + `maybe_wipe_obj_freeptr`
///    (DEAD — TINY off + the corpus caches' debug gate false —
///    SLUB_DEBUG_ON unset + no debug flags — recorded).
/// 2. else: `i = refill_objects(s, p, flags, size, size)`; `i < size`
///    → error: `__kmem_cache_free_bulk(s, i, p)` + false; else
///    [stat(ALLOC_SLOWPATH) — dead] + true.
pub fn __kmem_cache_alloc_bulk(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    p: &mut [u64],
) -> Result<bool, SlabError> {
    // [1. the debug branch — dead (recorded; the corpus discipline).]
    // 2. the refill path (min = max = size).
    let size = p.len();
    let i = refill_objects(
        state,
        model,
        zonelist,
        cache_id,
        p,
        gfp,
        size as u32,
        size as u32,
    )?;
    if (i as usize) < size {
        // error: the partial free-back.
        __kmem_cache_free_bulk(state, model, cache_id, &mut p[..i as usize])?;
        return Ok(false);
    }
    // [stat(ALLOC_SLOWPATH) — dead.]
    Ok(true)
}

/// `kmem_cache_alloc_bulk_noprof(s, flags, size, p)` (slub.c:
/// 7580-7641) — the public bulk alloc entry.
///
/// The baseline flow (cited):
/// 1. `!size` → false.
/// 2. `slab_pre_alloc_hook(s, flags)` (≡ identity — FAILSLAB off +
///    `flags &= gfp_allowed_mask` — recorded).
/// 3. `kfence_obj = kfence_alloc(...)` ≡ NULL (KFENCE off — the
///    size-1 shortcut + the random-insert + the `__kfence_free`
///    rollback branches DEAD — recorded).
/// 4. `i = alloc_from_pcs_bulk(s, size, p)`; `i < size` →
///    `__kmem_cache_alloc_bulk(s, flags, size - i, p + i)`; the
///    failure → `i > 0` → `__kmem_cache_free_bulk(s, i, p)` + false.
/// 5. `slab_post_alloc_hook(s, flags, size, p, &ac)` ≡ true
///    (init = slab_want_init_on_alloc = false — INIT_ON_ALLOC off +
///    no __GFP_ZERO; kasan identity; MEMCG off — recorded).
pub fn kmem_cache_alloc_bulk(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    cache_id: u32,
    gfp: u32,
    p: &mut [u64],
) -> Result<bool, SlabError> {
    // 1. the size gate.
    if p.is_empty() {
        return Ok(false);
    }
    // 2. slab_pre_alloc_hook (the mask; the hook ≡ identity).
    let gfp = gfp & state.gfp_allowed_mask;
    // [3. kfence_obj ≡ NULL — recorded dead.]
    // 4. the fast path + the slow-path remainder.
    let i = alloc_from_pcs_bulk(state, cache_id, p)? as usize;
    let slow = if i < p.len() {
        __kmem_cache_alloc_bulk(state, model, zonelist, cache_id, gfp, &mut p[i..])
    } else {
        Ok(true)
    };
    match slow {
        Ok(true) => {}
        Ok(false) => {
            if i > 0 {
                __kmem_cache_free_bulk(state, model, cache_id, &mut p[..i])?;
            }
            return Ok(false);
        }
        Err(error) => {
            // The pin's false-return arm frees the fast-path prefix before
            // returning.  A model error must not bypass that ownership
            // handoff merely because the slow path used `Err` instead of
            // `false`.  If the cleanup also fails, return the cleanup error
            // and retain the original error for the next observer.
            if i > 0 {
                if let Err(cleanup_error) =
                    __kmem_cache_free_bulk(state, model, cache_id, &mut p[..i])
                {
                    state.set_restore_error(error);
                    return Err(cleanup_error);
                }
            }
            return Err(error);
        }
    }
    // [5. the kfence insert — dead (recorded).]
    // [the post-alloc hook ≡ true — recorded.]
    Ok(true)
}

// ---------------------------------------------------------------------------
// The large-kmalloc path (___kmalloc_large_node — slub.c:5422-5450; the
// M-B.19b vmalloc_init unlock — the vmap_init_nodes consumer
// mm/vmalloc.c:5472 kmalloc_objs(*vn, 4, GFP_NOWAIT): the product
// 4 × 6272 = 25088 > KMALLOC_MAX_CACHE_SIZE → THIS path, order 3).
// ---------------------------------------------------------------------------

/// `___kmalloc_large_node(size, flags, node)` (slub.c:5422-5450 — the
/// :5417-5421 comment: "To avoid unnecessary overhead, we pass through
/// large allocation requests directly to the page allocator. We use
/// __GFP_COMP, because we will need to know the allocation order to
/// free the pages properly in kfree.").
///
/// Transcription (the baseline order of operations):
/// 1. `order = get_order(size)` (:5426 — getorder.h). **The model
///    order boundary**: `order > MAX_PAGE_ORDER` → the baseline's
///    `__alloc_pages` cannot satisfy (no zone's free_area covers an
///    order above the maximum) → NULL; the model's store is capped at
///    [`MAX_PAGE_ORDER`] → `Ok(None)` (outcome-equivalent — the
///    vmap_init_nodes pr_err path :5477-5479 consumes the NULL).
/// 2. `flags & GFP_SLAB_BUG_MASK` → `kmalloc_fix_flags` (:5428-5430 —
///    slab_common.c:1068-1078 — pr_warn + dump_stack + the mask
///    clear). The corpus gfp never trips (GFP_NOWAIT = 0x2800 — bits
///    11/13 ⊂ GFP_BITS_MASK, no DMA32/HIGHMEM) → fail-loud guard (the
///    [`crate::sheaf::new_slab`] SlabBugFlags precedent).
/// 3. `flags |= __GFP_COMP` (:5432 — the kfree order knowledge; the
///    decode-inert bit: migratetype/zone read bits 0-5/0xF).
/// 4. `node == NUMA_NO_NODE` → `alloc_frozen_pages_noprof(flags,
///    order)` (:5434-5435); the node branch (:5436-5438 —
///    `__alloc_frozen_pages_noprof(flags, order, node, NULL,
///    ALLOC_DEFAULT)`) — single-node outcome-equivalent (the
///    [`crate::slab::alloc_slab_page`] precedent: node ∉ {-1, 0} →
///    UnexpectedNode fail-loud). The frozen convention: the page-
///    ownership wrapper — selection-outcome-equivalent to the buddy
///    call (the buddy model is the authority; recorded). The zonelist
///    walk + the alloc_flags 0 convention = [`crate::slab::
///    alloc_slab_page`].
/// 5. success (:5440-5444): `ptr = page_address(page)` — the model's
///    object identity = `base_pfn << 12` (the slab_address convention);
///    vmstat `NR_SLAB_UNRECLAIMABLE_B += PAGE_SIZE << order`
///    (:5441-5442 — UNCONDITIONAL: the large path does NOT decode
///    RECLAIMABLE — no `kmalloc_type` read); `__SetPageLargeKmalloc`
///    (:5443 — the [`crate::slab::LargeKmallocTable`]).
/// 6. the kasan/kmemleak/kmsan hooks (:5446-5448) — dead (config off).
pub fn kmalloc_large(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    size: u32,
    gfp: u32,
    node: i32,
) -> Result<Option<u64>, SlabError> {
    // 2. the bug-mask guard FIRST (the baseline's order of operations —
    //    the warn fires before the allocation attempt).
    if gfp & GFP_SLAB_BUG_MASK != 0 {
        return Err(SlabError::SlabBugFlags(gfp));
    }
    // 1. the order (get_order — getorder.h; the model boundary).
    let order = get_order(size as u64);
    if order > MAX_PAGE_ORDER as i32 {
        // The baseline NULL (the zonelist walk cannot satisfy an order
        // above the maximum — recorded at the function doc).
        return Ok(None);
    }
    // 4. the node boundary (the alloc_slab_page precedent).
    if node != NUMA_NO_NODE && node != 0 {
        return Err(SlabError::UnexpectedNode(node));
    }
    // 3. the __GFP_COMP addition (:5432) + the walk (the frozen
    //    convention recorded — alloc_frozen_pages_noprof ≡ the buddy
    //    selection; alloc_flags 0 = the alloc_slab_page convention).
    let flags = gfp | gfp::GFP_COMP;
    let ac = model.prepare_alloc_context(flags);
    let pfn = model
        .get_page_from_freelist(flags, zonelist, order as u32, 0, &ac)
        .map_err(SlabError::Buddy)?;
    match pfn {
        Some(pfn) => {
            // 5. the success side (:5440-5444).
            state.vmstat.unreclaimable_b += (PAGE_SIZE as u64) << order;
            state.large_kmalloc.record(pfn, order as u32)?;
            // page_address ≡ base_pfn << 12 (the slab_address identity
            // convention — the model's address abstraction).
            Ok(Some(pfn << 12))
        }
        None => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// The kmalloc charging entry (__do_kmalloc_node — slub.c:5475-5499).
// ---------------------------------------------------------------------------

/// `kmalloc_charge(size, gfp, alloc_flags, node)` — the sheaf-charging
/// kmalloc (the `__alloc_empty_sheaf` → `kmalloc_flags` →
/// `__kmalloc_flags_noprof` → `__do_kmalloc_node` chain).
///
/// The baseline flow (cited — `__do_kmalloc_node` slub.c:5475-5499):
/// 1. `size > KMALLOC_MAX_CACHE_SIZE` → `__kmalloc_large_node_noprof`
///    (the large-kmalloc path — [`kmalloc_large`]; the M-B.19b
///    transcription — the vmap_init_nodes consumer mm/vmalloc.c:5472).
/// 2. `!size` → ZERO_SIZE_PTR (the charging never requests 0 — the
///    model FAILS LOUD — recorded).
/// 3. `s = kmalloc_slab(size, b, flags, token, ac->alloc_flags)` — the
///    type decode ([`kmalloc_type_decode`]) + the index decode
///    ([`kmalloc_index_decode`]) → the cache id (the
///    [`KmallocSheafMaps`]).
/// 4. `ret = slab_alloc_node(s, flags, node, ac)` — the recursion
///    (the alloc_flags flow: the NO_RECURSE guard terminates the
///    kmalloc-cache self-recursion — recorded at
///    [`__alloc_empty_sheaf`]).
/// 5. [kasan_kmalloc / trace — dead.]
pub fn kmalloc_charge_tracked(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    size: u32,
    gfp: u32,
    alloc_flags: u32,
    node: i32,
) -> Result<Option<ChargedObject>, SlabError> {
    // 1. the large branch (slub.c:5482-5487 — the trace_kmalloc dead).
    if size > KMALLOC_MAX_CACHE_SIZE {
        let object = kmalloc_large(state, model, zonelist, size, gfp, node)?;
        return Ok(object.map(|addr| ChargedObject {
            addr,
            cache_id: KMALLOC_CACHE_MISSING,
        }));
    }
    // 2. the zero boundary (the charging never requests 0 — fail-loud).
    if size == 0 {
        return Err(SlabError::KmallocChargeZero);
    }
    // 3. the decode.
    let ty = kmalloc_type_decode(gfp);
    let idx = kmalloc_index_decode(size);
    let cache_id = state.kmalloc_maps.caches[ty as usize][idx as usize];
    if cache_id == KMALLOC_CACHE_MISSING {
        return Err(SlabError::KmallocCacheMissing(ty as u32, idx));
    }
    // 4. the recursion.
    let ac = SlabAllocContext {
        orig_size: size,
        alloc_flags,
    };
    let object = slab_alloc_node(state, model, zonelist, cache_id, gfp, node, ac)?;
    Ok(object.map(|addr| ChargedObject { addr, cache_id }))
}

pub fn kmalloc_charge(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    size: u32,
    gfp: u32,
    alloc_flags: u32,
    node: i32,
) -> Result<Option<u64>, SlabError> {
    Ok(
        kmalloc_charge_tracked(state, model, zonelist, size, gfp, alloc_flags, node)?
            .map(|charged| charged.addr),
    )
}

/// `size_mul(a, b)` — saturating multiplication (overflow.h:330-338 —
/// saturates to SIZE_MAX on overflow). The crate's u32 kmalloc sizes
/// saturate to u32::MAX: an overflowed size takes the large path
/// ([`kmalloc_large`]) whose get_order (20) exceeds MAX_PAGE_ORDER (10)
/// → Ok(None) (the allocation fails) — faithful to the baseline (where
/// SIZE_MAX also fails the kmalloc → NULL).
pub const fn size_mul(a: u32, b: u32) -> u32 {
    match a.checked_mul(b) {
        Some(p) => p,
        None => u32::MAX,
    }
}

/// `kmalloc_objs(obj_size, count, gfp)` — allocate an array of COUNT
/// objects of obj_size bytes (slab.h:1136-1137 — kmalloc_objs →
/// __alloc_objs(kmalloc, gfp, type, COUNT) → kmalloc(size_mul(sizeof,
/// COUNT), gfp); __alloc_objs is slab.h:1078-1092 — the product goes
/// through `size_mul` (overflow.h:330-338), THEN kmalloc). Plain
/// kmalloc passes NUMA_NO_NODE (slub.c:5520 — the `node` parameter
/// keeps that default at the call site). Used by vmap_init_nodes
/// (mm/vmalloc.c:5472 — kmalloc_objs(*vn, n, GFP_NOWAIT)). Delegates
/// to [`kmalloc_charge`] with the multiplied size.
#[allow(clippy::too_many_arguments)]
pub fn kmalloc_objs(
    state: &mut SlubState,
    model: &mut BuddyObjModel<'_>,
    zonelist: &[usize],
    obj_size: u32,
    count: u32,
    gfp: u32,
    alloc_flags: u32,
    node: i32,
) -> Result<Option<u64>, SlabError> {
    let size = size_mul(obj_size, count);
    kmalloc_charge(state, model, zonelist, size, gfp, alloc_flags, node)
}
