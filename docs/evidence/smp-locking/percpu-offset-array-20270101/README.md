# Published `__per_cpu_offset` — 2027-01-01

> **Superseded candidate.** See [superseded.md](superseded.md); this is
> preserved history, not the current verification claim.

## Implementation

The payload now has a real 64-entry `u64` `__per_cpu_offset` array in BSS.
`setup_percpu.c:165` is implemented by `f5_per_cpu_offset_init`, which writes
and verifies `delta + pcpu_unit_offsets[cpu]` for every possible CPU before the
existing `per_cpu()` setup copies. `f16d3_percpu_offset_ptr` resolves
`per_cpu_ptr()` through that published array for topology, hot-unplug, and the
per-CPU initialization callers. The existing raw layout resolver remains only
for direct GS-relative current-CPU reads; it is not used as a substitute for
`per_cpu_ptr()`.

Candidate image: `6fcd5f98c7d985a5176ab6393a689b5fa1be117b4b0ee2ebd226e100b3edcde2`.
The `.data..percpu` section is `0xb0`/176 bytes with seven templates plus
alignment padding; the new offset array is a separate `0x200`-byte BSS object.
Build record and `xtask verify` output are in `build/`.

## Live evidence

- The normal four-CPU boot completes with `percpu: Embedded 10 pages/cpu
  s176 r8192 d32592 u524288` and no model panic.
- The array-only injection probe in `live/` first observes distinct raw and
  published offsets and a control topology result of `1`. It then assigns
  `__per_cpu_offset[1] = __per_cpu_offset[2]` without changing the raw layout.
  CPU 1's direct callin bytes remain `0 1 0 0`, while the production
  `f16d3_cpu_to_apicid(1)` reader returns CPU 2's topology value `2` instead of
  the raw value `1`. This is fault-injection evidence, not a normal boot pass.
- The normal hot-unplug probe in `hotplug/` clears CPU 2's published APIC ID,
  preserves its ACPI UID and the persistent/early maps, leaves possible at
  `0xf`, and changes present/online from `0xf` to `0xb`. The first probe log
  retained an incorrect possible-mask assertion; the corrected rerun passes.

`this_cpu_off` remains open: the payload has no live `raw_cpu_ptr` caller that
would justify claiming its publication through unrelated AP, topology, or
preemption accesses.

Clippy exits `101` on the same pre-existing denied `redundant_comparisons` in
HEAD and the candidate; normalized diagnostics match after supplying the
xtask-generated build input to the baseline. `cargo fmt --check` likewise
reports only the same five pre-existing HEAD hunks. Logs are in `build/`.

Debug job `918510a28fa2` passed **2,664 tests**, with zero failures and zero
ignores. The first release launch `00660d24541f` stopped at the required skills
preflight before running tests; its receipt is preserved. Release rerun job
`81baba04b352` then passed **2,664 tests**, with zero failures and zero ignores.
Both raw logs have staged/current input SHA256
`f36aab4e4e8386f98f98b58d50db9d784992393008b89f09422cb28ccec93740`.
Q35 job `9f9f10d7125f` exited `0` with **20/20 DIFF-PASS** checks and every boot
on attempt 1. Its raw logs, metadata, comparisons, and input identity are
preserved in `final-matrix/`.
