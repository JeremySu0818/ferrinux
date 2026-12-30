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

## Current milestone: bounded socket cnx-advice option completion

Keep `smp` active/`recheck`; evidence and unresolved MPS/SMP gates are in
`PROGRESS.md` and `docs/evidence/smp-locking/`. Earlier socket and MPC units
remain bounded; do not reopen completed MPC extent/unknown-entry work.

Earlier netlink units remain partial; evidence: `docs/evidence/smp-locking/`.
Commit `287ef0ac` completed the bounded SO_BUSY_POLL unit. The bounded
SO_CNX_ADVICE candidate image `ed3bd4be3599…` passes `xtask verify`; workspace
exercise passed 2,403 tests; live DIFF-PASS is 343 bytes per side; matrix
passed 20/20 with no retries. Next review and commit this unit, then evaluate
another unblocked socket option without assuming credentials, allocator
behavior, scheduler support, or implementing blocking waits. Runtime netns
busy-poll sysctl mutation and actual scheduling remain open.
SO_RCVTIMEO/SO_SNDTIMEO negative-second logging is blocked on a live
current-task comm/PID and rate-limit producer. LSM and general socket behavior,
reuseport accounting and CPU selection, global timestamp enablement,
timestamping records, PHC binding, ancillary delivery, error-queue
selection/delivery (including EPOLLPRI), filter attachment/detachment, buffer-lock
enforcement, other `sk_userlocks` producers, priority ancillary delivery, exact
receive-memory accounting, general socket/sysfs, allocation failure, listener
RCU, CRNG, and remaining SMP/RCU/IRQ/online gates stay open. `SO_PRIORITY`
still needs live credentials.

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
