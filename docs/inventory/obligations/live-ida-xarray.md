# Live XArray/IDA integration obligations

The 2026-12-30 `rust/lib/idr` candidate replaces the former flat IDA bitmap
with XArray value entries and 128-byte/1,024-bit bitmaps, and connects ACPI
per-HID instance allocation to it.  Host boundary, failure, lifecycle, and
pinned differential tests pass, and the normal payload matrix passes.  These
results do not close the following obligations:

- **Production RCU producer:** no live production caller currently leaves an
  XArray callback pending on the outgoing CPU.  Establish a real XArray/SLUB
  `call_rcu` producer through a production caller, then verify callback
  identity, reader preservation, migration, and failure unwind through the
  ACPI offline path.  The disposable probe and host IDA tests are not
  acceptance evidence.  The pinned `xa_node_free` and
  `radix_tree_node_rcu_free` paths are the relevant producers to audit next;
  the payload's vmalloc shrink callbacks remain fail-loud because reclaim is
  not running, so they are not a producer either.  The `memory_blocks` caller
  in `drivers/base/memory.c` is also configuration-gated here:
  `CONFIG_MEMORY_HOTPLUG` is not set in the pinned defconfig.
- **Allocation domain and synchronization:** the bitmap cache is a bounded
  128-object model pool, and the IDA/XArray host environment is serialized.
  Prove dynamic allocation behavior over the full `INT_MAX` domain and the
  pinned caller synchronization/locking requirements; do not present the
  bounded pool as unlimited Linux storage.
- **Per-HID lifetime:** `HidCounters::free` releases an ID but does not remove
  a bus-id object after `ida_is_empty`.  Implement that removal only with a
  proof that no XArray node or callback still refers to the storage.  Never
  drop or move a live XArray while callbacks remain pending.
- **Payload reachability:** normal compressed-boot matrix success does not
  exercise hot-add allocation or outgoing-CPU cleanup.  The separate initrd
  scan/install differentials are in
  `docs/evidence/smp-locking/initrd-scan-20261230/final/`; they do not exercise
  hot-add allocation or production RCU.  The uncompressed
  `f15 tables rsdp-bootparam out of model 0x0` sentinel and the other general
  AML, scheduler/IRQ, topology, registry/descriptor, and malformed-initrd
  gates remain independent and open.

Evidence for the bounded candidate is in
`docs/evidence/smp-locking/ida-xarray-20261230/`.
