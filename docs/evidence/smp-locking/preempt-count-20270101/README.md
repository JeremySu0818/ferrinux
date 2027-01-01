# Per-CPU preemption count — 2027-01-01

## Implementation

The payload now has a real `.data..percpu` `u64` `__preempt_count` template.
The template retains `INIT_PREEMPT_COUNT` (`1`); at the first payload initcall
boundary, every possible embedded instance is initialized to `PREEMPT_ENABLED`
(`0x8000000000000000`), matching the reference's initcall-time raw value.
Both initcall environments use atomic per-CPU reads and compare-exchange writes
that preserve `PREEMPT_NEED_RESCHED`. Earlier scheduler transitions and the
complete per-CPU hot-section layout remain separate open units.

Candidate image: `375470b06e007d4a4d3057b41ac4f789d3739e2dc65e962f3ae1ad4adee12fa5`.
The payload section remains `0xa0` bytes with six templates. Build record and
`xtask verify` output are in `build/`.

## Completed verification

- Debug job `af9438a769d7` and release job `b5679f1e9ee2` each passed **2,664
  tests**, with zero failures and zero ignores. Their staged and current
  Rust/tools/tests input SHA256 was
  `25f6fc219e246a991ff9d03a46cf3fa1df7125c0b657ddd8a0ec17fad6301b09`.
  Raw logs and driver receipts are preserved here.
- The focused `initcall_tests` target passed all 12 tests.
- The normal four-CPU boot completes without a preemption warning. The
  injection probe in `live/` verifies raw `PREEMPT_ENABLED` before injection,
  sets only the low count bits to `7`, observes the initcall imbalance warning,
  and verifies restoration to raw `PREEMPT_ENABLED` before the next initcall.
  The payload then stops at its existing no-imbalance endstate gate; this is
  fault-injection evidence, not a normal boot pass.
- The matching reference injection in `reference/` also warns and restores the
  counter and completes with QEMU exit `99`. The reference emits the fuller
  `initcall ...+0x0/0x10` and `WARNING: init/main.c:1388 ...` records. Rust's
  existing renderer emits only the stable initcall imbalance line and then its
  model endstate panic; that logging difference remains an open boundary and
  is not normalized or counted as a differential pass.

## Q35 matrix

Matrix job `8d89ecfe2aa7` passed **20/20** comparisons, with every boot on
attempt 1 and no model panic or preemption warning. See `final-matrix/` for the
raw attempts, logs, metadata, and comparison reports.

## Open boundaries

Clippy exits `101` on the payload's pre-existing denied `redundant_comparisons`;
the new counter code adds no diagnostic. Existing payload formatting and
no-std-unwind lint debt remains documented in `build/`.

The complete per-CPU variable set, earlier scheduler transitions, new-chunk
creation and population, exact NPROC/reservation geometry, dynamic registry
storage, live SMP/RCU behavior, exact warning rendering, and successful hotplug
reinsertion remain open. This is a bounded preemption-counter milestone, not
full rewrite completion.
