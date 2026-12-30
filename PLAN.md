# Dependency order

## Bounded resume

Limit the three startup files to 12 KiB combined. Use the AGENTS.md startup
procedure once. Check the working tree, recent commits and reference HEAD.

```sh
git status --short -- . ':(top,exclude)prompts/**'
git log -3 --format=fuller -- . ':(top,exclude)prompts/**'
git -C ../ferrinux-ref/linux rev-parse HEAD
```

Verify the pin against docs/provenance.md; recover a missing checkout from it.
Run `python3 tools/tests/dependencies.py` for actionable work. Use [the index](docs/index.md)
for the active obligation/evidence. Verify claims against code, tests and raw logs.
Read at most three supporting documents per lookup (120 lines each), locate symbols
first, and repeat targeted lookups. Keep pin, task, invariants, evidence, blockers
and next action in summaries; retrieval limits never limit verification.

## Current milestone: bounded socket SO_NOFCS evaluation

Keep `smp` active/`recheck`; evidence and unresolved MPS/SMP gates are in
`PROGRESS.md` and `docs/evidence/smp-locking/`. Earlier socket and MPC units
remain bounded; do not reopen completed MPC extent/unknown-entry work.

Earlier netlink units remain partial. NO_ENOBUFS image `ba341b4c…` passes
`xtask verify`; workspace `b9b547831906` passed 2,387 tests; live DIFF-PASS is
1,617 bytes; matrix `99097cc7f767` passed 20/20 (one reg256 PIT retry); failed
`556bcfa22a34` is archived. Commit `6784a398` completed that unit. SO_RXQ_OVFL image `933c6534…` passes `xtask verify`;
workspace `c31e78546d28` and a full release run passed 2,388 tests; live
DIFF-PASS is 542 bytes per side; matrix `cf888395b975` passed 20/20 with no
retries. Commit `e946beff` completed that unit. SO_WIFI_STATUS image `6dcd4c1d…`
passes `xtask verify`; workspace `1dfbb1532c1e` and a full release run passed
2,389 tests; live DIFF-PASS is 548 bytes per side; matrix `a8529499c8d5` passed
20/20 with no retries. Commit `a3dfd1c1` completed that unit. SO_NOFCS image
`305fe2c0…` passes `xtask verify`; workspace `7c643b17e8cc` and a full release
run passed 2,390 tests; live DIFF-PASS is 536 bytes per side; matrix `00c495a58677`
passed 20/20 with no retries. Finalize the evidence and commit this bounded unit.
Other flags, exact receive-memory accounting,
socket/sysfs, allocation failure, listener RCU, and the remaining SMP/RCU/IRQ/
online gates stay open. `SO_PRIORITY` still needs live credentials.

## Dependency closure

After prerequisite changes, check the [register](docs/inventory/dependency-tracking.md)
against both call graphs; record missing inputs, indirect consumers and config
variants. For every changed, corrected or newly available input, even closed
ones, run both commands; the second invalidates that input and affected consumers.

```sh
python3 tools/tests/dependencies.py ID
python3 tools/tests/dependencies.py --reopen ID
```

Treat prior proof as historical. Integrate real producers and reverify state,
errors, effects and logs through each consumer while preserving original gates.
In cycles keep a viable entry active and repeat impact checks until every edge
is resolved; close cycles together only after testing both directions. Partial
work never discharges a gate.

## Dependency gates

Follow actual callers for each configuration. An edge means a prerequisite
for a functional claim. Bootstrap dependencies may require several passes.

1. Pin and reproduce each reference configuration/fixture. Maintain source
   inventory, Kconfig/ABI mappings, exceptions and build interfaces across
   architectures; gate ports on matching evidence.
2. Trace boot/hardware setup from init/main.c through arch setup, memblock,
   zones, buddy and mm_core_init to kmem_cache_init. Prove ownership, layout,
   unwind and recycling through a real allocator consumer; see
   [allocator audit](docs/inventory/foundations.md).
3. Establish execution and lifetime support alongside allocation. Verify
   interrupt state, atomics, lock order, preemption, scheduler, timers and
   RCU grace periods before shared mutable consumers. Preserve early single
   CPU paths and validate SMP separately.
4. Replace bounded stores through those primitives. Prove Maple Tree range
   updates and page-table effects for MM. Prove VFS object ownership, name
   storage, descriptor growth and final release. Integrate credentials,
   capabilities, namespaces, ACLs and LSM hooks before permission claims.
5. Trace process creation, exec, faults, signals and syscall dispatch through
   real consumers; connect VFS, page cache, writeback, block and filesystems.
   Use bus, IRQ, DMA and driver lifecycle prerequisites for devices/networking.
   Recheck all baseline areas, including modules, security, cgroups, tooling and
   installation.

For every edge apply [verification](docs/engineering/verification.md).
Repair a failing prerequisite before expanding dependents. Existing partial
consumers supply tests and integration points. Boot line order never selects
the next unit.
