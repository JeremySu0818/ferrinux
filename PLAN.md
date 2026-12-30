# Dependency order

## Bounded resume

Limit the three startup files to 12 KiB combined. Use the AGENTS.md startup
procedure once. Check the working tree, recent commits and reference HEAD.

```sh
git status --short -- . ':(top,exclude)prompts/**'
git log -3 --format=fuller -- . ':(top,exclude)prompts/**'
git -C ../ferrinux-ref/linux rev-parse HEAD
```

Verify the full pin against docs/provenance.md before reference use. Recover
a missing checkout from that record. Run `python3 tools/tests/dependencies.py`
for actionable work. Use [the index](docs/index.md) for the active obligation,
mapping and nearest evidence. Verify claims against code, tests and raw logs.
Read up to three supporting documents per lookup, 120 lines each. Locate symbols
first. Repeat targeted lookups as needed without preloading ledgers or inventories.
Keep pin, task, invariants, evidence paths, blockers and next action in summaries.
Retrieval limits never limit verification or implementation.

## Current milestone after the `_PDC` candidate

Keep `smp` active/`recheck`.  Commit `0e9ba1d0` has 2,199 workspace tests and
matrix `29f182ec8959` 20/20; commit `da7797b3` has 2,201 tests and
matrix `92a69727d62d` 20/20 on image `cd93a5b3…`.  The failed `18405dbe2813`
capture and independent retries are preserved.  The `_PDC` candidate passed
workspace `cbd6db3ee1eb` (2,202 tests) and matrix `6688012c89c5` (20/20 on
`f49da826…`; one permitted `flag512` PIT retry).  Idle, namespace, feature/Xen,
and missing-MADT/RCU gates stay open.  Evidence:
`docs/evidence/smp-locking/pdc-vendor-20261230/`.  Next implement the
missing-selected-MADT fallback or
establish a real production vmalloc/XArray/SLUB producer with explicit CPU
ownership and stable callback storage; never substitute a synthetic callback
or force a result.

## Dependency closure

After prerequisite changes, check the [register](docs/inventory/dependency-tracking.md)
against both call graphs; record missing inputs, indirect consumers and config
variants. For every changed, corrected or newly available input, even closed
ones, run both commands; the second invalidates that input and affected consumers.

```sh
python3 tools/tests/dependencies.py ID
python3 tools/tests/dependencies.py --reopen ID
```

Treat prior proof as historical. Integrate real producers, retire approximations,
and reverify state, errors, effects and logs through each consumer. Preserve
original gates. In cycles keep a viable entry active and implement the minimum
on either side; repeat impact checks until every edge is resolved. Close cycles
together only after testing every direction. Partial work never discharges a gate.

## Dependency gates

Follow actual callers for each configuration. An edge means a prerequisite
for a functional claim. Bootstrap dependencies may require several passes.

1. Pin and reproduce each reference configuration and fixture. Maintain
   source inventory, Kconfig and ABI mappings, exception register and build
   interfaces across all architectures. Gate each port on matching evidence.
2. Trace boot and hardware setup through init/main.c start_kernel,
   arch setup, memblock, zones, buddy and mm_core_init into kmem_cache_init.
   Prove page ownership, layout, failure unwind and recycling through a real
   allocator consumer. See [allocator audit](docs/inventory/foundations.md).
3. Establish execution and lifetime support alongside allocation. Verify
   interrupt state, atomics, lock order, preemption, scheduler, timers and
   RCU grace periods before shared mutable consumers. Preserve early single
   CPU paths and validate SMP separately.
4. Replace bounded stores through those primitives. Prove Maple Tree range
   updates and page-table effects for MM. Prove VFS object ownership, name
   storage, descriptor growth and final release. Integrate credentials,
   capabilities, namespaces, ACLs and LSM hooks before permission claims.
5. Trace process creation, exec, faults, signals and syscall dispatch through
   real consumers. Connect VFS, page cache, writeback, block and filesystems.
   Use bus, IRQ, DMA and driver lifecycle prerequisites for devices and
   networking. Recheck all remaining baseline areas against inventory,
   including modules, security, cgroups, tooling and installation.

For every edge apply [verification](docs/engineering/verification.md).
Repair a failing prerequisite before expanding dependents. Existing partial
consumers supply tests and integration points. Boot line order never selects
the next unit.
