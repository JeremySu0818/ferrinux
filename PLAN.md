# Dependencies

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
Verify claims against code, tests, logs. Read at most three supporting
documents (120 lines each) per lookup, locate symbols first, and keep pin, task,
invariants, evidence, blockers and next action in summaries.

## Credentials

Keep `smp` active/`recheck`; earlier socket/netlink/MPC units remain partial;
do not reopen completed MPC extent/unknown-entry work.

Initial `setregid` passes on `bc6feb26…`; final2
`setreuid` image `13776c26…` passes workspace 2461 and its 42-line DIFF-PASS.
The final NPROC milestone `c0304329…` adds flag-aware memblock accounting, a
real brk arena/used-extent reservation, a pre-ACPI snapshot, and bounded NPROC
`getrlimit`; workspace 2478 and matrix 20/20 pass on that image. Exact probe
remains DIFF-FAIL (reference 7881, Rust 8030), with cross-image reservation
geometry unresolved. Evidence: `docs/evidence/smp-locking/nproc-order-final-20261231/`.
The runtime mutation follow-up `ef69b96b…` adds current/max pairs and current-init
`setrlimit`/`prlimit64`. Workspace job `68fa78cc773b` passed 2,483 tests and
final Q35 matrix job `c8f86ca41c01` passed 20/20 with no retries. All 31
post-initial transition lines match; the initial geometry DIFF-FAIL remains open.
Evidence: `docs/evidence/smp-locking/nproc-mutation-20261231/`.

PCI VT8235 `10cf69ef…`; initramfs gzip `969eb871…`
(workspace `15c409668482` 2,498; Q35 `619c13ac267e` 20/20).
Ctime `7ddb22fa…`: workspace `09fdfbe53dc1` (2515), Q35 `ddda47942cd9`
(20/20), build/verify `9f02f510b7a0`; hardlink, file/socket, uid/gid/mtime,
block, and live-ctime differentials pass with timing tolerance. Route/deferred/
RAR0 and `nanosleep` partial; large `krealloc`, runtime NAPI, netns
busy-poll, route-cache, CRNG, allocator/RCU/IRQ/online/SMP, socket/sysfs,
kobject lifetime/names, and initramfs general VFS, decompression, and full
no-init/root mount gates remain open.

The next bounded timekeeping syscall unit is real task CPU-time/timer support:
common/alarm sleep, timekeeping-backed reads, and `clock_getres` are implemented
on image `4ebd8b2b…`, and `getcpu` passed a fresh 20/20 matrix on `ff361c64…`.
Valid process-CPU sleep/gettime requests still return `-ENOSYS` and the reference
`PROCESS_1MS` probe timed out. Establish real task CPU-time/timer producers
before changing those paths; keep the general scheduler and `smp` gates open.

## Dependency closure

After prerequisite changes, check the [register](docs/inventory/dependency-tracking.md)
against both call graphs; record missing inputs, indirect consumers and config
variants. For every changed or newly available input, run both commands; the
second invalidates that input and affected consumers.

```sh
python3 tools/tests/dependencies.py ID
python3 tools/tests/dependencies.py --reopen ID
```

Prior proof is historical. Reverify producers, state, errors, effects and
logs through consumers without closing gates. In cycles keep a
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
