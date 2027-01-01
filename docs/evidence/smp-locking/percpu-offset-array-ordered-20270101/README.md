# Ordered published `__per_cpu_offset` — 2027-01-01

## Implementation

The payload has a real 64-entry `u64` `__per_cpu_offset` array in BSS.
`setup_percpu.c:165-180` is implemented as one per-CPU loop: for each possible
CPU it publishes and verifies `delta + pcpu_unit_offsets[cpu]`, assigns the
CPU number through `per_cpu()`, copies the early APIC/ACPI IDs through
`per_cpu()`, and retires the early pointers only after the final copy.
`f16d3_percpu_offset_ptr` resolves `per_cpu_ptr()` through the published array
for topology, hot-unplug, and these initialization callers. The raw layout
resolver remains only for direct GS-relative current-CPU reads.

Candidate image: `98b6ab5f50ce6c0303f8b69fc9aff42655101b5d20edc6988571a3890e611736`.
A formatting-only follow-up produced this final image; final-named workspace,
live, and matrix logs are used for the final source identity, while the earlier
ordered debug receipt remains preserved.
The `.data..percpu` section is `0xb0`/176 bytes with seven templates plus
alignment padding; the offset array is a separate `0x200`-byte BSS object.
Build record and `xtask verify` output are in `build/`.

## Live evidence

- The normal four-CPU boot completes with `percpu: Embedded 10 pages/cpu
  s176 r8192 d32592 u524288` and no model panic.
- The array-only injection probe in `live/` observes a control topology result
  of `1`, then assigns `__per_cpu_offset[1] = __per_cpu_offset[2]` without
  changing the raw layout. CPU 1's direct callin bytes remain `0 1 0 0`, while
  the production `f16d3_cpu_to_apicid(1)` reader returns CPU 2's value `2`
  instead of the raw value `1`.
- The normal hot-unplug probe in `hotplug/` clears CPU 2's published APIC ID,
  preserves its ACPI UID and persistent/early maps, leaves possible at `0xf`,
  and changes present/online from `0xf` to `0xb`.
- Fresh 512 MiB regular and `ferrinux.meminfo` controls in `512-probe/` and
  `flag512-probe/` also pass their matching reference/Rust comparisons and
  specialized checkers. They are separate reproductions, not replacements for
  the original matrix attempt.

The earlier array candidate is preserved as superseded because its whole-array
initialization changed failure-path ordering. `this_cpu_off` and the array's
`__ro_after_init` page protection remain open; no live payload `raw_cpu_ptr`
caller justifies claiming `this_cpu_off` through unrelated accesses.

Final debug job `157708697337` passed **2,664 tests**, with zero failures and
zero ignores; its raw log has staged/current input SHA256
`25f45eb65ec6f2fb6817e751e44f220f1b143f8a41aef7951312c63db601515b`.
Clippy exits `101` on the same pre-existing denied `redundant_comparisons` in
HEAD and the final candidate; normalized diagnostics match. The final formatting
check reports only the same five pre-existing HEAD hunks. Logs are in `build/`.
Final release job `54a743d99469` also passed **2,664 tests**, with zero
failures and zero ignores and the same input SHA256. The first final matrix
job `11bdf2af399f` failed **19/20** because `reg512` timed out before kernel
output; its complete evidence is in `failed-final-matrix/`. Fresh 512 MiB
regular and flag controls passed. Rerun job `34da41c37e0a` exited `0` with
**20/20 DIFF-PASS** checks and every boot on attempt 1; its raw evidence is in
`final-matrix/`.
