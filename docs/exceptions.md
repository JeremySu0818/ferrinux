# Exceptions register — non-Rust components

Per AGENTS.md: *"Assembly, linker scripts, build tooling, firmware blobs and
unavoidable external interfaces may remain in their appropriate formats;
inventory and justify each exception. Do not silently classify kernel logic
as an exception."*

Every component that is not Rust kernel logic must appear here with:
location, format, justification, size/scope, and review notes. This register
is part of the acceptance criteria.

## E-001 — x86_64 real-mode boot interface stubs (approved, minimal)

- **Location**: `arch/x86/boot/` (created: `setup.S` + `setup.ld`). Payload-side 32/64-bit mode-switch stubs: `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`
  (`global_asm!`).
- **Format**: GNU-as syntax assembly (`.code16`/`.code32`/`.code64` blocks)
  for the setup block, assembled by binutils as invoked by `xtask`;
  payload mode-switch stubs use rustc `global_asm!` (LLVM integrated
  assembler, AT&T syntax via a leading `.att_syntax` directive — the
  toolchain dialect constraints are probe-verified in
  `tests/asm-syntax/`).
- **Scope (M-B.1)**: entry normalization at block+0x200 (segments/stack per
  loader contract), A20 enable port sequences, int 15h E820 invocation,
  setup_sig integrity check, bss zeroing (`rep stosl`), GDT load + CR0.PE +
  far jump, 32-bit flat landing, PAE/EFER.LME/CR0.PG long-mode switch,
  register handoff (%esi/%rsi = zeropage). The 2027-01-01 setup-debug
  follow-up also includes the real-mode boolean-option scanner mirroring
  `arch/x86/boot/cmdline.c:100-156` and the BIOS `putchar`/`puts` interface
  needed by `arch/x86/boot/main.c:140-143`. The setup-stage early-serial
  increment adds the valued-option scanner and UART initialization/transmission
  routines mirroring `arch/x86/boot/early_serial_console.c` and `tty.c`.
  These are bounded real-mode interface routines, not a C backend. The
  compressed stub's Rust serial/video legs are not covered by this assembly
  exception; its remaining TDX/SEV/EFI paths and the payload-side console gate
  remain separate open work. Fixed-sequence
  fallback cascades (e.g., A20 methods) mirror documented baseline behavior
  and are annotated line-by-line in the source; no additional open-ended
  logic may be added without revising this exception.
- **Justification**:
  1. Stable rustc 1.99 has no 16-bit real-mode codegen; real mode is
     mandatory on the BIOS/SeaBIOS-linuxboot path (verified: QEMU `-kernel`
     rejects bare ELF without PVH note; PVH path is Xen-specific).
  2. These sequences are direct CPU/firmware interface code (port I/O, BIOS
     interrupt invocation, mode switches) — the "unavoidable external
     interfaces" category. The baseline itself splits this layer the same way
     (asm: header.S/pmjump.S/bioscall.S; logic: `-m16` C in main.c etc.).
  3. Payload-side substantive logic (zeropage finalization, e820
     validation/merging, cmdline handling, console, MM, scheduling, ...) is
     Rust at 32/64-bit above the mode switch. The setup-time boolean scanner
     and BIOS character output are the narrow exception required because they
     execute before that switch and stable rustc cannot generate 16-bit code;
     no baseline object code is linked or transpiled.
- **Review notes**: each stub reviewed against the corresponding baseline
  behavior contract documented in `docs/design/x86-boot-slice.md`; sizes
  tracked per milestone; register updated when milestones land.
  M-B.1 (2026-12-17): stubs proven end-to-end under the fixed QEMU
  conditions (verdict RAN-TO-END; capture
  `tests/golden/ferrinux-mb1-boot.log`); component sizes in
  `dist/build-record-mb1.json`; debug record
  `docs/evidence/mb1-boot-debug-20261217/`.
  M-B.2 (2026-12-17): e820 collection corrected to the 20-byte packed
  uapi stride/width (baseline arch/x86/boot/memory.c:22/28) — the M-B.1
  24-byte form was self-consistent for our own reader but violated the
  ABI a kernel consumes (differential finding; see
  `docs/evidence/mb2-diff-20261217/README.md`). Capture
  `tests/golden/ferrinux-mb2-boot.log`; DIFF-PASS report
  `docs/evidence/mb2-diff-20261217/report.txt`.
  The 2027-01-01 `debug-early-console-final` follow-up adds the bounded
  setup-time `debug` scanner and BIOS output routine. Its default-BIOS
  quiet/parser differentials and image verification are recorded under
  `docs/evidence/debug-early-console-final-20270101/`; earlier attempts are
  retained in its `raw-attempts/` archive. The corrected parser preserves the
  pinned callee-saved registers and `calll`/`retl` ABI; the earlier interrupted
  and failed matrices are retained as unverified evidence; retry job
  `bd62c8044fea` passed 20/20. Early-serial option handling, capture-dependent
  stdio fragments, and full verbose-log parity remain open.
  This is not a claim that the real-mode migration is Rust-only or that all
  console behavior is complete.

## Inventory placeholders (to be filled as discovered)

- Firmware blobs: baseline `firmware/`-loaded blobs are *loaded by drivers*
  (not in-tree kernel logic); in-tree firmware-adjacent content inventoried
  via `docs/inventory/06-build-artifacts.md`. No Ferrinux exception yet.
- Linker scripts: baseline `.lds`/setup.ld equivalents — Ferrinux will use
  Rust-authored linker scripts (tooling category); registered when created.
- Build tooling: `tools/xtask` (Rust), inventory/test scripts (Python/shell —
  tooling category, not kernel logic).

## E-002 — pinned VMA test driver

`tools/oracle/vma/` contains a Python runner, a C allocation interceptor
and a C fixture driver. These host tests need the upstream userspace
headers and direct access to Linux static VMA helpers. The runner builds
only in a disposable export. No C object is linked into Ferrinux. Review
the injection scope and observable fields in the
[comparison record](evidence/directional-munmap-20261228/brk-protect/README.md).
The later `move-cleanup-20261229` probe is the same disposable host-test
category: its scratch userspace stubs and C fixture are not linked into
Ferrinux or used as a production backend.

The [MADV_REMOVE audit](evidence/mm-audit-20261229/README.md) also
uses a disposable host fixture. The archived C declarations and driver
call the pinned static madvise_remove function with instrumented file
and lock operations. This lets the test observe the arguments and
reference lifetime at the VFS boundary without changing the pin.
Only the host probe consumes these fragments.

## E-003 — x86-64 syscall transition

The syscall_entry block in rust/arch/x86/kernel/kernel-x86-64/src/main.rs
uses global_asm for the stack switch, register frame and SYSRET. Rust
requires an established stack before entry. The 21-word frame follows
asm/ptrace.h and calling.h. Only the BSP enters this path. Dispatch and
exit policy stay in Rust. The syscall-frame-20261231 test uses assembly
to inspect the red zone before any compiler-generated stack use.

## Status

| id | component | status |
|---|---|---|
| E-001 | x86_64 real-mode/PM/LME boot stubs | implemented; verified in QEMU boot (M-B.1, 2026-12-17) |
| E-002 | VMA reference driver | host verification only |
| E-003 | x86-64 syscall stub | Q35 frame and register tests |
