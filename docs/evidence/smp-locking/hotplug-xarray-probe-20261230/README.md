# Disposable XArray RCU migration probe

This directory preserves a disposable experiment from Ferrinux HEAD
`b7d5f02ab63c4235849029bc2b8988d03ef1b287`.  It is **not** a production
integration or a new acceptance pass.  The production source baseline is that
HEAD with `smp` in `recheck`.

## Probe and build

The export at `/tmp/opencode/ferrinux-probe` was made from that HEAD.  Its only
changes are recorded in `probe.patch`:

- add the in-tree `xarray` dependency to the payload;
- after `mb18f4_vbq_init`, store and erase index 64 in CPU 1's real per-CPU
  `vmap_blocks` XArray, using `xa_mk_value(9)`;
- select the modeled current task CPU 1 for this probe and make the probe's
  `xa_node_free` use that CPU instead of the production BSP-only helper.

The index-64 operation allocates a root and a leaf node.  Erasing it queues
both real `xa_node_free` callbacks; no callback is constructed by the probe.
The payload built and verified with image SHA256
`f538789739a11834995b2a4181afa7b465363ba3e28bc5e11e9f686ca732fa3b`
(`payload-build-record.json`).

## Live observation

Reproducer (the script and raw output are preserved here):

```sh
python3 /tmp/opencode/ferrinux-smp-repro/qmp_xarray_chain.py
```

Before QMP removal of CPU 1, CPU 1 had two callbacks in this order:

1. XArray node slot 1, `RcuHead` `0x1403ce8`;
2. XArray node slot 0, `RcuHead` `0x1403aa8`.

Both `RcuHead.func` values equal the payload's real
`radix_tree_node_rcu_free` symbol (`0x1114180`).  After the same QMP removal,
CPU 0 had the identical head/next/function/node sequence and length 2, while
CPU 1 was empty.  CPU 0 was empty before removal.  The online mask was `0xd`,
QEMU exited 0, and all chain checks passed (`qmp-chain.log`).  The serial log
also retains the pre-existing `Checked W+X mappings: FAILED` line; that known
limitation is not a probe pass (`qmp-serial.log`).

The corrected layout observations are `RcuData::cblist` offset 16,
`SegCbList::len` offset 104, and `Slot` value offset 0.  Earlier scratch dumps
that read offset 0 as the callback head were invalid; `qmp-normal.log` and
`qmp-chain.log` use the corrected offsets.

## Limit kept open

This proves the real XArray → `call_rcu` → offline migration mechanism only in
the modified disposable export.  It does not provide a live production
caller.  Production `xa_node_free` still uses `rcu_data_this_cpu()` (CPU 0),
and the payload has no production XArray mutation caller.  No probe-only
callback or hotplug operation was promoted.  The permanent producer and the
possible/present/online topology work remain open; see `PROGRESS.md`.
