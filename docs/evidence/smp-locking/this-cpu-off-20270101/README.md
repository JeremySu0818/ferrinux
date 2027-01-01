# Published `this_cpu_off` — 2027-01-01

> **Superseded, uncommitted candidate.** See [superseded.md](superseded.md).
> This directory is preserved history, not a current verification claim.

## Implementation

The payload now has a real `.data..percpu` `u64` `this_cpu_off` template.
`setup_percpu.c:166` semantics are implemented by `f5_this_cpu_off_init`, which
writes and verifies `delta + unit_off[cpu]` for every possible unit before AP
bring-up. Runtime per-CPU consumers use `f16d3_percpu_published_ptr`, which reads
that published offset; initialization paths retain raw layout resolution so the
offset variable can be initialized without recursion.

Candidate image: `dfc1037fcd8907880b93e9301686921746f9b5603700e512eb335dcdba789b02`.
The payload section remains `0xb0` bytes with eight templates. Build record and
`xtask verify` output are in `build/`.

## Live evidence

- The normal four-CPU boot completes with `percpu: Embedded 10 pages/cpu
  s176 r8192 d32592 u524288` and no model panic.
- The offset probe in `live/` reads distinct initial offsets for CPUs 1 and 2,
  then assigns CPU 1's `this_cpu_off` to CPU 2's value. The first subsequent
  `F21_CALLIN` write has CPU 1 clear and CPU 2 set, demonstrating that AP entry
  resolves through the published offset rather than recomputing the original
  unit offset. This is fault-injection evidence, not a normal boot pass.

Clippy exits `101` on the payload's pre-existing denied `redundant_comparisons`;
the new offset code adds no diagnostic. `cargo fmt --check -p kernel-x86-64`
exits `1` on the same five pre-existing hunks in HEAD and the candidate; the
normalized diagnostics match exactly, and no new offset-code formatting hunk
is reported. Existing formatting and no-std-unwind lint debt remains documented
in `build/`.

The complete per-CPU variable set, earlier scheduler transitions, new-chunk
creation and population, exact NPROC/reservation geometry, dynamic registry
storage, live SMP/RCU behavior, exact warning rendering, and successful hotplug
reinsertion remain open. Debug job `07c40e32d02c` passed **2,664 tests**, with zero failures and zero
ignores. Its staged and current Rust/tools/tests input SHA256 was
`3c3d0c3b51c81c462435e57a5454e1dee580ea9413e54bfa60b3b3b667e3e0d4`.
Release job `dd67358141bf` also passed **2,664 tests**, with zero failures and
zero ignores and the same input SHA256.

Q35 job `ea442ebdf961` exited `1`: **18/20 comparisons passed**. The two
failures are `flag-4096` `check_meminfo` and `check_rcu_window`; all eight
boots used image `dfc1037f…`, completed on attempt 1, and have the same
Rust/tools/tests input SHA256 as the workspace jobs. The raw `flag-4096`
log ends its kernel protocol stream after `..TIMER`, then contains the
initramfs start/completion markers without a `Memory:` line or `Run /init`
line. The failed matrix, runner receipts, comparison reports, and input
identity are preserved in `failed-matrix/`. The failed attempt remains preserved;
the rerun below is the candidate gate. A focused fresh 4096 MiB probe in
`focused-flag4096/` later produced a full
Rust capture and passed `check_meminfo`, `check_rcu_window`, and the
matching-reference `compare_boot`.

The full matrix rerun job `522f6589b13f` exited `0` with **20/20 DIFF-PASS**
checks and every boot on attempt 1. Its raw logs, metadata, comparisons, and
input identity are preserved in `final-matrix/`.
