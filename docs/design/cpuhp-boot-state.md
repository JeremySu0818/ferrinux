# CPUHP boot-state constructor boundary

Status: design note for the next payload integration unit; not implemented.

The pinned per-CPU `cpuhp_state` initializer has zero `state`, `target`, and
`bringup` fields (thus `CPUHP_OFFLINE` for secondary possible CPUs). Only
`boot_cpu_hotplug_init` publishes the BSP as `CPUHP_ONLINE`
(`kernel/cpu.c:3174-3181`). The current all-online `SlubState::new()` is an
intentional differential-corpus fixture and must remain unchanged for its
existing tests.

A payload-only `const fn` in `kernel-x86-64/src/main.rs` can instead build the
boot state from `SlubState::new()` and override the public CPUHP arrays:
CPU 0 is `CPUHP_ONLINE`; secondary possible CPUs are `CPUHP_OFFLINE`; targets
match those states; `bringup` is false; `cpu_online` contains only CPU 0.
Use that constructor for `MB13E_SLUB_STATE`. This avoids changing the SLUB
crate or its differential fixtures and gives the later BP/AP walk a valid
initial state without inventing an offline transition.

The zonelist used by SLUB callbacks must also be retained for the kick-loop
caller. Do not pass an artificial empty zonelist. `Mb9ZoneModel` is created at
`main.rs:30408` and remains in scope through the `mb33_smpbringup_window` call
at `main.rs:30720`; there is one F21 caller. The bounded design is therefore to
produce one `Mb9Zonelist` value (four entries plus length) from `zone_present`
in the existing descending order, pass its slice to `mb13e_slub_init`, and thread
the same value through `mb33_smpbringup_window` to `f21_bringup_secondary_cpus`.
This avoids a mutable global and preserves the current allocation order.
The audited `mb13e`, `mb23a`, network-hash, page-table, vmalloc, vmap and
`mb12` builders all use the same descending `zone_present` predicate;
`MB9_MAX_NR_ZONES` and `buddy::MAX_NR_ZONES` are both four. Using that
predicate for the new producer therefore preserves the existing allocation
order, while migrating every duplicate builder remains separate cleanup. If a
later AP-resident callback needs the list after that boot frame returns, move
the same value to stable static storage then; do not retain a stack reference.
The full AP STARTING/no-fail and later AP online phases remain separate work;
this note does not claim a complete online implementation.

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
online bit. The payload's `f21_ap_entry` currently performs RCU boot initialization
and sets `F21_ONLINE` (`main.rs:15269`, `15280`), but performs neither the BP SLUB
callback nor this architecture-to-SLUB mask handoff.

## Required online-publication handoff

`F21_ONLINE` and `SlubState::cpu_online` are separate producers. The current AP
entry publishes `F21_ONLINE` at `main.rs:15280`; changing only the SLUB static's
initializer would leave the SLUB mask offline after that publication. The next
unit must define a serialized control-CPU handoff that updates the SLUB mask at
the same logical online transition, before any SLUB flush/shrink observer can
consume it. The AP must not concurrently mutate `MB13E_SLUB_STATE`.

The distinguishing input is secondary CPU 1: its SLUB state and online bit are
offline before AP publication and online afterward. A constructor-only patch
fails the second half of that observation. Until the handoff and retained
zonelist have a live caller and regression, the initializer change remains
blocked rather than being presented as AP online closure.
