# Distinct per-CPU calibration state — 2027-01-02

## Implementation

The payload now keeps three separate pieces of state instead of the former
merged `F21_LPJ` slots:

- embedded `cpu_loops_per_jiffy`, written by `calibrate_delay`;
- embedded `CpuInfo`, whose pinned `loops_per_jiffy` field is written by AP
  identification/finalization and `ap_calibrate_delay`; and
- the atomic global `loops_per_jiffy`.

`arch_x86_mm::CpuInfo` preserves the reference layout (`0x178` bytes,
`loops_per_jiffy` at `0x158`) and exposes only that implemented field. Other
CPU-info fields are not fabricated or exposed. The per-CPU offset publisher
resolves each embedded instance; no reference-sized padding or reservation is
added.

## Verification

- `arch-x86-mm`: 15 debug and 15 release tests pass, including the layout and
  independent-storage regression. Clippy and rustfmt pass for the touched crate.
- Workspace debug job `273a8ffc385c` and final job `82b083ddf1e5`: 2,778 tests,
  zero failures/ignores. Release job `66d845da7d71`: the same 2,778 tests pass.
  Original logs and input identities are preserved here.
- Build job `e0db22cf24b4` and verification job `9284ec75bdda` pass on image
  `269e7bb0b8bc532273a1521ee60f6245dd7d62754226036f19e506a34517f955`.
- `ap3-entry/gdb.log` is an intentional kill at CPU 3 calibration entry:
  `cpu_loops=0` while `cpu_info=0x383f3b`. `ap3-park/gdb.log` is an intentional
  kill at CPU 3 park: both objects are populated. These are state observations,
  not boot passes.
- `rcu-window.txt` records a `DIFF-PASS` from `check_rcu_window.py` on the
  completed candidate boot log, including the calibration family and the
  structural host-measured lines.
- `matrix-final/` records the pinned-QEMU-11.1.4 Q35 matrix: 20/20 checks
  pass, all eight boots reach the model on attempt 1, and every comparison is
  `DIFF-PASS`. The earlier host-QEMU-11.2.0 attempt remains in
  `matrix-invalid/` as a configuration diagnostic.
- Matched normal probes in `nproc/` reach `NPROC:done`: candidate
  `CUR=MAX=8028`, reference `CUR=MAX=7881`; `RC=0`, `BADRC=-22`, and
  `NULLRC=-14` match. The result remains **DIFF-FAIL**. The runner's ambiguous
  verdicts are retained; they are not completion claims.

The early geometry capture has 37 reserved regions versus the reference's 39
and `RUST_NR_PAGES=0x7d727`. The image's actual per-CPU section is `0x230`
bytes with ten templates. No NPROC value, reservation, or reference geometry
has been tuned.

## Failed diagnostic attempts

`live-probe-failed/`, `ap-probe-failed/`, and `ap-hbreak-failed/` preserve the
initial GDB handshake/thread-control failures and the software-text-breakpoint
attempt overwritten by payload decompression. The successful probes use
conditional hardware execution breakpoints and intentional kills.

## Open gates

The pinned-QEMU Q35 matrix passes 20/20; `matrix-final/` contains the complete
raw logs and comparisons. `matrix-invalid/` preserves the earlier
host-QEMU-11.2.0 attempt and its configuration mismatch; it is not a candidate
result. Initial direct-map
page-table production, the complete per-CPU variable set, metadata producers,
exact reservation geometry, NPROC, and general SMP/RCU/scheduler behavior
remain open. See `../reserve-end/` and `../reference-pgt/` for the separate
reservation-producer investigation.
