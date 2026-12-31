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

## Current milestone: bounded credential transitions

Keep `smp` active/`recheck`; unresolved MPS/SMP gates are in `PROGRESS.md` and
`docs/evidence/smp-locking/`. Earlier socket/netlink/MPC units remain partial; do
not reopen completed MPC extent/unknown-entry work.

The initial-namespace `setuid`/`setgid`/`setresuid`/`setresgid`/`getresuid`/
`getresgid`/`setfsuid`/`setfsgid`/`setregid` units are implemented and verified
on image `bc6feb26…`; evidence: `docs/evidence/smp-locking/setregid-20261231/`.
Workspace 069f0e6d073d passed 2432 tests; matrix bba605391313 passed 20/20 with no retries.
They do not close user namespaces, exec, `prepare_creds`/ucounts, LSM/audit,
general user-memory mappings beyond the init ELF/stack, or general runtime parity.
Busy-poll/SO_MARK/SO_SNDBUFFORCE verified on `4a7971d3…`/`260f0091…`/`4a4b7392…`;
next analyze user-namespace and genuine `net_ratelimit()`/deferred-printk producers.
Do not assume scheduler support, blocking waits, or SMP parity.

Large `krealloc` remains model-only; no live caller or old-free/dual-error closure
is claimed. Runtime NAPI assignment and netns busy-poll sysctl mutation/scheduling
remain open. All other socket, timestamp, ancillary, filter, buffer, allocator,
listener-RCU, route-cache, CRNG, and RCU/IRQ/online/SMP gates remain open. Kobject
follow-up requires real kernfs name/lifetime storage; no refcount substitution.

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
