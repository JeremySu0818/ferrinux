# Per-CPU CPU number — 2027-01-01

## Implementation

The payload now has a real `.data..percpu` `u32` `cpu_number` template.
`setup_percpu.c:167` semantics are implemented by `f5_cpu_number_init`, which
writes and verifies each possible CPU's number before AP bring-up. AP entry
reads that published value through `f5_cpu_number` and uses it for the existing
callin, RCU, synchronization, calibration, and online transitions. Invalid
values retain the existing fail-loud AP-poison path. Other hardcoded CPU-zero
callers remain separate open work.

Candidate image: `7807aea07b62397c4eb968ff5efeb22dcf29c69f709a9bc75d6912f2c4313be5`.
The payload section is `0xb0` bytes with seven templates. Build record and
`xtask verify` output are in `build/`.

## Live evidence

- The normal four-CPU boot completes with `percpu: Embedded 10 pages/cpu
  s176 r8192 d32592 u524288` and no model panic.
- The AP-entry probe in `live/` reads `cpu_number=1` for CPU 1, then injects
  `0xff` into only that published instance. The guest reaches the existing
  `FERRINUX-PANIC-MODEL: f21 ap-poison` path, demonstrating that AP entry uses
  the per-CPU value rather than ignoring it. This is fault-injection evidence,
  not a normal boot pass.

Clippy exits `101` on the payload's pre-existing denied `redundant_comparisons`;
the new CPU-number code adds no diagnostic. Existing formatting and no-std-unwind
lint debt remains documented in `build/`.

The complete per-CPU variable set, earlier scheduler transitions, new-chunk
creation and population, exact NPROC/reservation geometry, dynamic registry
storage, live SMP/RCU behavior, exact warning rendering, and successful hotplug
reinsertion remain open. Debug job `8923a04338a7` and release job `7556c2814450`
each passed **2,664 tests**, with zero failures and zero ignores. Their staged
and current Rust/tools/tests input SHA256 was
`af93a6ba7829b71fa3b3c06834cd9a097441f888e634d372f8d0044374af74ba`.
Q35 matrix job `83dbf4815c73` passed **20/20** comparisons, with every boot on
attempt 1 and no model panic. See `final-matrix/` for the raw attempts, logs,
metadata, and comparison reports.
