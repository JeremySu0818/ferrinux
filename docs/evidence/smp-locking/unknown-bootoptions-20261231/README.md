# Unknown boot-option collection and printing — 2026-12-31

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Implementation boundary

The change adds `rust/kernel/init/src/unknown.rs` and pinned name tables in
`known.rs`, connects them to `f5_parse_boot_options`, and adds the real
`print_unknown_bootoptions` allocation/formatting/notice/free path in
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.  The first parse prints before
the after-dashes `set_init_arg` pass.  `NextArg::remaining` supplies that saved
slice without a second approximation of the delimiter.

The name tables were extracted from the pinned defconfig vmlinux `__param` and
`__setup` sections: 554 parameter entries and 345 setup entries (152 early,
193 non-early).  They contain names, not handler implementations.  Early/delimiter
handling and the sysctl aliases, bootloader identifiers, and pre-repair dot
filter are modeled from the pinned C.  Malformed non-early setup-handler return
values remain an open parity gate; no claim of complete handler parity is made.
The initial exec-stack argv/envp consumer also remains open.

## Counterexample and internal witness

`counterexample.md` records the source branches and distinguishing inputs.
`before/` preserves the same-input Q35 reproduction: reference image
`eed554fa…` printed the `nokaslr` notice while old candidate image `0e1dc669…`
omitted it.  `oracle.c` is a test-only transcription used to check the array
boundaries; it is not linked into either kernel.

The live GDB witness in `gdb-second/` stops at the inlined free call in the
same image.  It shows a 9-byte extent at `0x7ffd51c0` containing
`" nokaslr\\0"`, with reserved count/total `18 / 0x2612ff3` before the free and
`17 / 0x2612fea` after it.  The first intentional-kill attempt is retained in
`gdb-first/`; the second preserves the raw GDB output.  Both harness jobs ended
with the expected missing-marker result after the GDB kill, not a boot pass.

## Build and verification results

- Build job `9895e5e513b3` passed with exit `0`; its raw log, build record, and
  staged-input identity are preserved here.  Image SHA-256 is
  `2f1582ce602f351d6b5681c581f33efb65bcbb993c8af4b8a6580cb8e9a8aa6f`.
  `xtask verify` passed on that immutable image.
- The fresh paired `nokaslr` boot in `after/` emits the same notice at the same
  log position on reference and candidate, with both harness runs reaching
  orderly shutdown.
- `probes/results.json` contains the original 14 paired cases, and
  `probes/quotes/results.json` adds seven quoted/empty-value cases.  Eighteen
  normal cases match the unknown-option messages and return `0`: baseline,
  bare/valued unknowns, dotted value versus dotted name, duplicate replacement,
  bootloader filters, both `--` forms, bare `init`, bare `initcall_blacklist`,
  `quiet`, and all seven quote forms.  These are message-level comparisons, not
  full-boot claims. The earlier `quiet` control was a **full-console DIFF-FAIL**
  on an older candidate image. A fresh current-image probe
  (`docs/evidence/smp-locking/quiet-current-20270101/`) is a normalized
  **DIFF-PASS**: both sides emit only the init completion records after CRLF/LF
  normalization. Full loglevel/debug parity remains open.
- The three overflow cases match the exact panic messages (`init`/`env`, and
  the after-dashes `init` case), but are **message-level passes only**.  The
  reference exits `4`; the candidate reaches the 60-second timeout with `3`
  after its existing `halt_forever` path.  Termination parity remains open and
  these are not full differential passes.  `results-initial.json` preserves the
  initial summary before the termination fields were separated.
- The failed workspace invocation `a2aac40eca91` is preserved as
  `workspace-failed-invocation.log`: it stopped before tests because the skill
  attestation had been reloaded.  It is not a test failure or a workspace pass.

## Pending and open gates

- Workspace job `9457fe0871c1` passed **2,550 tests** with zero failed and zero
  ignored across 414 result groups.  The original log, receipt, and exact
  staged-input snapshot are preserved; the receipt and current staged inputs
  match.
- Q35 matrix job `af198058f495` passed **20/20 DIFF-PASS** on the same immutable
  image.  All eight boots reached the model on attempt 1, with no retries or
  model panic sentinel; raw logs, comparisons, attempts, and input identity are
  preserved in `matrix/`.
- Allocation-failure injection for the unknown-string memblock allocation,
  malformed setup-handler return behavior, initial exec-stack argv/envp use,
  quiet/loglevel console suppression, panic termination parity, and the existing
  NPROC/reservation-geometry DIFF-FAIL remain open.  General VFS, PM/VT8237,
  dynamic registry/`krealloc`, and SMP gates are unchanged and remain open.
