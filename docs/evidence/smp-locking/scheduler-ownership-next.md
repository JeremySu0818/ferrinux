# Scheduler and sheaf ownership split — next implementation unit

## Current boundary

`SharedSlub` stores one `SlubState` and one `BuddyObjModel` behind a whole-state
read/write guard.  That is a serialized ownership foundation, not an SMP
scheduler.  `SlubState` also contains the cache registry, sheaf pool, node
lists, barns, per-CPU sheaf records, CPU IRQ/preemption state, RCU queues, and
flush state.  A shared `&SlubState` therefore cannot be used to mutate one
CPU's sheaf while another CPU mutates node or buddy state.

## Required ownership domains

1. **Per-CPU execution owner.**  Own the selected `cache_sheaves[cache][cpu]`,
   its `sheaf_locks[cache][cpu]`, and `cpus[cpu]`.  The owner carries an explicit
   CPU identity and the active local-lock/preemption token.  IRQ save/restore
   remains with the delivery owner through `release_delivery`.
2. **Shared node owner.**  Own `node_lists[cache]` and `barns[cache]` under the
   pinned node/barn locks.  The sheaf pool is shared allocator storage, not a
   per-CPU field; slot allocation and release need an explicit shared ownership
   protocol rather than an unsynchronized `&mut SheafPool`.
3. **Buddy/model owner.**  Own `BuddyObjModel` and its `PageData` backing bytes
   for freepointer writes and buddy allocation/free.  A node-list guard must not
   be used as a substitute for the backing-byte ownership guard.

The intended acquisition order is per-CPU sheaf lock, node-list lock, barn
lock, then buddy/model guard, except where the pinned path explicitly drops and
reacquires the sheaf lock for empty-sheaf allocation.  Every such drop needs an
explicit reacquisition token so cleanup cannot unlock a different owner.

## Distinguishing case

Two CPUs allocate and free objects from the same cache with independent main
sheaves while one CPU collects a node-partial prefix and the other writes a
freepointer.  A naïve shared `&SlubState` aliases the sheaf pool and page
backing.  The required result is independent per-CPU object identity, a coherent
node-partial chain, and no lost object or slot on trylock decline, overflow, or
rejected RCU handoff.

`__slab_free` and optimistic return need the node owner plus buddy/model guard.
Partial-node allocation and refill need the per-CPU owner, node owner, and
buddy/model guard in that order.  Owned deferred batches retain their entries
on failure; IRQ restoration precedes delivery-owner release, and node/sheaf
ownership is rolled back or retained explicitly on every error path.

## Gate

Do not close `smp` from this design or from host tests alone.  Closure requires
live per-CPU scheduler/IRQ callers, independent internal memory-path and
external differentials, failure injection, and the applicable Miri/VM evidence.
