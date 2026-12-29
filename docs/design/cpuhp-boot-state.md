# CPUHP boot-state constructor boundary

Status: bounded payload AP SLUB handoff implemented and QEMU-verified; full
AP/RCU offline and live hotplug work remains open.

The pinned per-CPU `cpuhp_state` initializer has zero `state`, `target`, and
`bringup` fields (thus `CPUHP_OFFLINE` for secondary possible CPUs). Only
`boot_cpu_hotplug_init` publishes the BSP as `CPUHP_ONLINE`
(`kernel/cpu.c:3174-3181`). The current all-online `SlubState::new()` is an
intentional differential-corpus fixture and must remain unchanged for its
existing tests.

The payload-only `slub_boot_state()` const fn in `kernel-x86-64/src/main.rs`
builds the boot state from `SlubState::new()` and overrides the public CPUHP
arrays: CPU 0 is `CPUHP_ONLINE`; secondary possible CPUs are `CPUHP_OFFLINE`;
targets match those states; `bringup` is false; `cpu_online` contains only
CPU 0. It is used for `MB13E_SLUB_STATE`. This avoids changing the SLUB crate
or its differential fixtures and gives the later BP/AP walk a valid initial
state without inventing an offline transition.

The zonelist used by SLUB callbacks must also be retained for the kick-loop
caller. Do not pass an artificial empty zonelist. `Mb9ZoneModel` is created at
`main.rs:30408` and remains in scope through the `mb33_smpbringup_window` call
at `main.rs:30720`; there is one F21 caller. The payload produces one
`Mb9Zonelist` value (four entries plus length) from `zone_present` in the
existing descending order, passes its slice to `mb13e_slub_init`, and threads
the same value through `mb33_smpbringup_window` to `f21_bringup_secondary_cpus`.
This avoids a mutable global and preserves the current allocation order.
The audited `mb13e`, `mb23a`, network-hash, page-table, vmalloc, vmap and
`mb12` builders all use the same descending `zone_present` predicate;
`MB9_MAX_NR_ZONES` and `buddy::MAX_NR_ZONES` are both four. Using that
predicate for the new producer therefore preserves the existing allocation
order, while migrating every duplicate builder remains separate cleanup. If a
later AP-resident callback needs the list after that boot frame returns, move
the same value to stable static storage then; do not retain a stack reference.
The bounded handoff implements AP STARTING and the later online range; offline
teardown remains separate work.

## Pinned callback/publication split

The pinned `ap_starting` calls `notify_cpu_starting` before TSC synchronization
(`arch/x86/kernel/smpboot.c:170-209`). `notify_cpu_starting` reports RCU starting
and invokes the AP STARTING range with no-fail semantics (`kernel/cpu.c:1576-1587`).
SLUB instead registers `slub_cpu_setup` at BP state `CPUHP_SLUB_DEAD`
(`mm/slub.c:8796-8797`), so that callback belongs to the control-CPU increasing
walk before `CPUHP_BP_KICK_AP`; the AP entry's RCU boot initialization is not a
substitute for either callback walk.

The later `set_cpu_online` at `smpboot.c:300-303` changes `__cpu_online_mask` and
its count (`kernel/cpu.c:3117-3135`). It is a separate publication from the AP
STARTING callbacks and from `slub_cpu_dead`, which deliberately does not own the
online bit. The payload's `f21_ap_entry` performs RCU boot initialization and sets
`F21_ONLINE` (`main.rs:15269`, `15280`). The control-CPU handoff now performs
the BP/AP SLUB walks and publishes `SlubState::cpu_online` at the corresponding
online transition.

## Required online-publication handoff

`F21_ONLINE` and `SlubState::cpu_online` are separate producers. The serialized
control-CPU handoff uses a distinct request through `F21_SYNC_REQ`: the AP waits
for the control CPU to complete AP STARTING, then publishes `F21_ONLINE`. The
control CPU updates the SLUB mask before advancing the later online range, so
no SLUB flush/shrink observer can consume a half-published state. The AP never
concurrently mutates `MB13E_SLUB_STATE`.

The distinguishing input is secondary CPU 1: its SLUB state and online bit are
offline before AP publication and online afterward. The payload-only constructor
and the live request/publication path cover that sequence. Full split-phase AP/
RCU online integration and live CPU hotplug remain separate open work.

## Offline teardown boundary

The pinned `rcutree_report_cpu_dead` (`kernel/rcu/tree.c:4468-4515`) reports a
required quiescent state before clearing `qsmaskinitnext`, and
`rcutree_dead_cpu` (`:4580-4583`) decrements `n_online_cpus`. The current Rust
RCU model still has no corresponding production offline operation; `cpuhp_offline`
covers only the SLUB callback registry. The linked queue transfer and kernel
barrier helper/state now exist, but they do not supply the dead-CPU mask/count
transition. Do not claim RCU offline closure. The next unit must define the
owner and locking for a reader spanning offline, callback migration, and retry,
and test those transitions through real callers.

## Offline counterexample and regression plan

Use CPU 1 with an RCU reader held across a grace-period enqueue and a deferred
callback queued for migration. A wrong implementation that only clears the
SLUB online bit leaves the RCU `qsmaskinitnext` bit and online count stale: the
grace period can wait for an offline CPU, and the count can be wrong after
retry. The pinned transition instead reports the required QS before clearing
the mask, migrates callbacks, and decrements the count once.

The regression must observe all of these independently: the reader remains
blocked before the offline QS, the mask is cleared after that QS, the callback
is retained or migrated exactly once, the online count decreases once, and a
subsequent online/retry restores a consistent state. A neighboring control
with no reader and no callback must show the same mask/count transition without
inventing work. This remains a design requirement, not an implemented or
verified offline path. SLUB now has per-CPU callback queues, an all-possible-
CPU barrier dispatch, inline offline queue migration
(`docs/design/offline-inline-migration.md`), and linked continuation transfer
(`docs/design/offline-linked-migration.md`). The kernel RCU barrier helper and
its sequence/head/snapshot/count/completion state are implemented and tested,
but the dead-CPU transition and live hotplug remain open. The AP handoff uses
the serialized control-CPU protocol and retained zonelist described above; an
AP never concurrently mutates `MB13E_SLUB_STATE`.

## Offline barrier prerequisite

Pinned `rcutree_migrate_callbacks` calls `rcu_barrier_entrain` before merging
callbacks. That operation uses `rcu_state.barrier_sequence`, `rdp->barrier_seq_snap`,
`rdp->barrier_head`, and `rcu_state.barrier_cpu_count`, together with the barrier
callback and completion machinery. The Rust kernel model now represents those
fields and helper operations and tests them in `barrier_tests.rs`. The SLUB
linked transfer has its own safe queue representation and does not silently
claim to be the same callback-list implementation.

The remaining offline work is the production dead-CPU driver: it must capture
the dead sequence/state, report the required quiescent state, migrate callbacks
through the real owner, and only then update masks/counts. The full blocking
kernel `rcu_barrier` driver and live hotplug integration are still open.

## RCU model prerequisites

The pinned structures also contain `cpu_started`, `rcu_ofl_gp_seq`,
`rcu_ofl_gp_state`, `rcu_onl_gp_seq`, and `rcu_onl_gp_state`
(`kernel/rcu/tree.h:198`, `:286-289`). `cpu_started`, `expmaskinitnext`
(`:67`), and the online/offline GP snapshot fields are represented. Online
fields are used for starting/retry history; offline fields have boot-time
representation but no offline transition consumes them. A complete offline
implementation must capture the dead sequence/state and add callback ownership
and barrier/entrain state before changing masks or counts; the helper/state now
exists, but the transition itself remains unimplemented. This is a model
prerequisite, not a license to invent placeholder state.

## Online snapshot transition (verified)

Pinned `rcu_boot_init_percpu_data` initializes every possible CPU's online and
offline sequence snapshots to `rcu_state.gp_seq` and both states to
`RCU_GP_CLEANED` (`kernel/rcu/tree.c:4217-4231`). The later
`rcutree_report_cpu_starting` captures the current global sequence and state
in the online fields before publishing `beenonline` (`:4438-4454`). The Rust
boot path now performs both transitions. The regression uses global
sequence/state `12`/`RCU_GP_DOING_FQS` for CPU 0, retains `12`/`RCU_GP_CLEANED`
for unstarted possible CPU 1, changes the global values to `20`/`RCU_GP_INIT`,
verifies that CPU 0's already-started retry preserves its old online snapshot,
and verifies CPU 1 captures the new values. It also verifies that both offline
snapshots remain at their boot values throughout starting. The pre-fix runs
fail with `0` instead of `12`; fixed focused tests pass 4/4 and complete RCU
suites pass 47/47 in debug and release. Evidence:
`docs/evidence/smp-locking/rcu-online-snapshots-20261229/` and
`docs/evidence/smp-locking/rcu-offline-boot-snapshots-20261229/`. The payload
build and `xtask verify` pass, and the pinned QEMU matrix passes 20/20 with
four regular-boot metadata conditions skipped; image SHA-256 is
`f54a8d636351916004052772bf36006d572ae521e29c72b6491da7bb557db054`.
Evidence: `docs/evidence/smp-locking/qemu-rcu-boot-snapshots-20261229/`.

## RCU retry counterexample (corrected model verified)

Pinned `rcutree_report_cpu_starting` computes `newcpu` from `expmaskinitnext`,
not `qsmaskinitnext`. CPU death clears `qsmaskinitnext` and `cpu_started` but
leaves `expmaskinitnext` and `beenonline` set. The corrected regression therefore
sets `beenonline = true`, `cpu_started = false`, `qsmaskinitnext = 0`,
`expmaskinitnext = 1 << 1`, `ncpus = 2`, and `n_online_cpus = 1`, then calls
`boot_smp_cpus_if_needed(1 << 1)` twice. The pin requires `ncpus = 2`, an online
count of 2, consistent masks, and no change on the second call.

The old-`qsmaskinitnext` control fails with `left: 3, right: 2`
(`docs/evidence/smp-locking/rcu-starting-model-20261229/control-before.log`);
the corrected control passes. Live focused RCU tests pass 23/23 in both
profiles, complete RCU debug and release suites pass 46/46 each, and workspace
debug and release each pass 2,059/2,059. Focused Miri job `aef31a7429c2` passed
7/7 and was ACKed after raw review. Evidence:
`docs/evidence/smp-locking/rcu-starting-model-20261229/README.md` and
`docs/evidence/smp-locking/slub-smp-focused-starting-model-20261229/README.md`.
Fresh full SLUB SMP Miri remains unverified; the bounded AP handoff does not
implement offline teardown, callback migration, or live CPU hotplug.
