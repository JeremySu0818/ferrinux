# `__per_cpu_offset` in `.data..ro_after_init` — 2027-01-01

## Implementation and layout

The staged payload change declares the existing 64-entry `__per_cpu_offset`
array in `.data..ro_after_init` and includes that input section in the
payload's `.rodata` output. The initialization loop and the distinction between
published `per_cpu_ptr` resolution and raw current-CPU resolution are unchanged.
This follows pinned `arch/x86/kernel/setup_percpu.c:32` and the
`RO_AFTER_INIT_DATA` placement in `include/asm-generic/vmlinux.lds.h`.

Candidate image: `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`.
`xtask verify` passed. `nm`/`readelf` place the 512-byte array at
`0x11ac4f8` inside `.rodata` (`0x117fcc0..0x11ac700`), not in BSS. The build
record is in `build/` and `dist/`.

## Live observations

- A normal four-CPU boot reached `FERRINUX-INIT: done, requesting orderly
  shutdown`; raw log and metadata are in `live/`.
- The read-only GDB/QEMU probe walked the live page tables after
  `mark_readonly`. The array page PTE was `0x80000000011ac001`
  (`present=1`, `RW=0`, `NX=1`); a later data-page control remained `RW=1`.
  The probe did not attempt a faulting store. Raw output and the probe are in
  `live/`.
- The serialized array probe reproduced the preserved control: raw and
  published offsets agreed before injection, the raw CPU-number instance
  remained `1`, and the published topology reader returned CPU `2` after the
  deliberate early-boot array injection. The injection occurs before
  `mark_readonly`; it is not a write to the protected page.
- The hot-unplug probe preserved persistent/early maps, cleared only CPU 2's
  published APIC ID, and observed possible `0xf`, present/online `0xf -> 0xb`.
  Its probe and serial log are in `hotplug/`.

These are bounded internal/state observations, not a claim of full per-CPU,
SMP, RCU, NPROC, or hotplug-reinsertion parity.

## Workspace and lint gates

- Debug job `6648c74539fd`: exit `0`, 426 result targets, **2,664 passed, 0
  failed, 0 ignored**. Original log: `workspace-debug.log.gz`.
- Actual release job `3889de8815e2`: exit `0`, optimized release profile,
  426 result targets, **2,664 passed, 0 failed, 0 ignored**. Original log:
  `workspace-release.log.gz`.
- The preserved offset-array `workspace-release-final.log.gz` was inspected
  and shows `target/debug`; it is not used as release proof for this candidate.
- Focused `arch-x86-mm` debug and release runs each passed **14 tests with 0
  failures and 0 ignores**; raw logs are in `build/`. The first debug logging
  invocation had a relative-`tee` path error, preserved separately; the
  corrected run is the counted result.
- Target Clippy diagnostics match the preserved HEAD/capacity baseline after
  path and line-number normalization. Formatting retains the same five
  pre-existing hunks. See `reports/lint-baseline.txt` and `build/`.
- The first debug launcher `796cba9d4d20` failed before Cargo started because
  its wrapper-log parent directory was absent; the receipt is preserved in
  `build/`. It is not a test result.

## Q35 matrix

Two earlier full-matrix jobs failed on the same image: `f182c676fbdd` with
**19/20 DIFF-PASS** (`reg4096` pre-kernel timeout) and `2b2dad8e4a45` with
**16/20 DIFF-PASS** (`flag512` pre-kernel timeout). Their complete raw logs,
reports, and job records are preserved in `failed-matrix/` and
`failed-matrix-rerun/`. Focused Rust and pinned-reference controls in
`reg4096-control/` and `flag512-control/` all completed and passed their
comparisons. Final job `27d57edcfcb3` exited `0` with **20/20 DIFF-PASS**; all
eight boots reached the model on attempt 1. Its raw evidence is in
`matrix-final/`. This closes only the candidate's Q35 matrix; the earlier
failures remain preserved.

## Remaining open gates

Full per-CPU contents and new-chunk creation/population, exact NPROC geometry,
registry dynamic storage, live SMP/RCU/IRQ/workers/offline/flush behavior,
exact warning rendering, non-COM1 UART readback, and successful hotplug
reinsertion remain open. The current payload also retains a non-page-aligned
`.rodata`/`.data` boundary, so the first data page shares the protection
boundary; that broader initmem layout issue is not resolved here. The
`__ro_after_init` observation above closes only the array's section placement
and measured page protection on this candidate; it does not close those broader
gates or establish full `mark_rodata_ro` parity.
