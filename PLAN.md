# Dependency order

## Bounded resume

Keep startup files within 12 KiB. Use the AGENTS.md startup procedure once;
check the working tree, recent commits and reference HEAD.

```sh
git status --short -- . ':(top,exclude)prompts/**'
git log -3 --format=fuller -- . ':(top,exclude)prompts/**'
git -C ../ferrinux-ref/linux rev-parse HEAD
```

Verify the pin in docs/provenance.md; recover missing checkouts from it.
Run `python3 tools/tests/dependencies.py`; use [the index](docs/index.md).
Verify claims against code, tests and raw logs. Read at most three supporting
documents (120 lines each) per lookup, locate symbols first, and keep pin, task,
invariants, evidence, blockers and next action in summaries.

## Milestone: credentials

Keep `smp` active/`recheck`; earlier socket/netlink/MPC units remain partial;
do not reopen completed MPC extent/unknown-entry work.

Initial-namespace transitions through `setregid` pass on `bc6feb26…`
(evidence `docs/evidence/smp-locking/setregid-20261231/`; workspace 2432,
matrix 20/20). Final2 `setreuid` image `13776c26…` adds pool-slot fail-closed
ownership and passes `xtask verify`, workspace 2461 tests (job `e6d6bdada950`),
and the 42-line live DIFF-PASS (job `04ec2deace72`); Q35 matrix job
`b2bfad5e50ff` passed 20/20 (one `reg2048` PIT retry). Evidence:
`docs/evidence/smp-locking/setreuid-final2-20261231/`. User namespaces, exec,
general LSM/audit, runtime NPROC, general mappings, and runtime parity remain
open. The exact memblock-estimated NPROC producer is the next credential
prerequisite.

The bounded route/deferred producer and real `nanosleep` pass final
differentials, 2444 workspace tests, and matrix `5b4612a639bd` (20/20) on image
`5b36a0fb…`; details: `docs/evidence/smp-locking/route-deferred-20261231/`.
Large `krealloc` remains model-only; runtime NAPI assignment and netns
busy-poll sysctl mutation/scheduling remain open. Other socket, timestamp,
ancillary, filter, buffer, allocator, listener-RCU, route-cache, CRNG, and
RCU/IRQ/online/SMP gates remain open. Kobject follow-up requires real kernfs
name/lifetime storage, not a refcount substitution.

## Dependency closure

After prerequisite changes, check the [register](docs/inventory/dependency-tracking.md)
against both call graphs; record missing inputs, indirect consumers and config
variants. For every changed or newly available input, run both commands; the
second invalidates that input and affected consumers.

```sh
python3 tools/tests/dependencies.py ID
python3 tools/tests/dependencies.py --reopen ID
```

Treat prior proof as historical. Reverify producers, state, errors, effects and
logs through each consumer without closing original gates. In cycles keep a
viable entry active and repeat impact checks until every edge is resolved; close
cycles together only after testing both directions. Partial work never discharges
a gate.

## Dependency gates

Follow actual callers for each configuration; an edge is a functional
prerequisite. Bootstrap dependencies may require several passes.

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
