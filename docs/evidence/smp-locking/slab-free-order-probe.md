# Empty-slab discard ordering probe

The pinned `__slab_free` empty-slab branch unlocks `n->list_lock` at
`mm/slub.c:5902` and only then calls `discard_slab` at `:5904`; that calls
`dec_slabs_node` at `:3573`.  The Rust implementation called
`NodeLists::dec_slabs` before `unlock_irqrestore`.

A disposable copy was made from the pre-fix HEAD with:

```sh
git archive HEAD rust | tar -x -C /tmp/opencode/slab-free-probe
```

The copy added a scratch-only `DEC_LOCK_HELD` atomic observation in
`NodeLists::dec_slabs` and an assertion to `sh8_free_core` requiring the
pin's post-unlock state.  No production test hook was added.

Before the fix, the probe failed with:

```text
dec_slabs ran while the node list lock was held
```

See `slab-free-order-before.log.gz`.  After moving the decrement to the
post-unlock `discard_slab` position and copying that production `sheaf.rs`
into the same instrumented copy, the identical `sh8_free_core` probe passed;
see `slab-free-order-after.log.gz`.

The production change leaves list removal, IRQ restoration, and deferred
free ordering unchanged.  The full sheaf, SLUB, workspace, differential,
payload, Miri, and QEMU gates are recorded separately in this directory.
