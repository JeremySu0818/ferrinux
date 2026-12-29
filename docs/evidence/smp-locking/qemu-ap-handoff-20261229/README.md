# QEMU matrix for serialized AP SLUB handoff — 2026-12-29

Job `0ffb6e04dafa` passed with exit `0`, ended at `1798549063.2475348`, and
its completion notice was delivered. The matrix reports **20/20 DIFF-PASS**.

- Eight boots (`reg` and `flag` at 256, 512, 2048, and 4096 MiB) reached the
  model on the first attempt; there were no retries.
- Every raw boot log contains exactly one
  `FERRINUX-INIT: done, requesting orderly shutdown` sentinel and no panic,
  `FERRINUX-PANIC-MODEL`, or `pit-fail` marker. Every log reports
  `smp: Brought up 1 node, 4 CPUs`.
- All eight runner receipts say `RAN-TO-END (isa-debug-exit)` and name
  `/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin` as the kernel.
- All 20 comparison files are present and report `DIFF-PASS`. Four
  regular-boot condition-equivalence checks are explicitly `SKIPPED` because
  replacement `.meta` files were not supplied.

The complete 37-file matrix is preserved in `matrix-raw.tar.gz`; the original
runner output is `runner.log`. `input-identity.txt` records the tested source
and image identity.

## Tested input identity

The job used a live snapshot with base HEAD
`a88f01fa08b5b985d4f86b49881303220490d6e8`; current main HEAD and reference
HEAD remain that base and pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
The tested live Rust content is the serialized AP handoff in exactly three
staged files: `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`,
`rust/mm/slub/src/cpuhp.rs`, and `rust/mm/slub/tests/cpuhp_up_tests.rs`.
There are no unstaged or untracked Rust, `tools`, or `tests` inputs.
`input-identity.txt` records their index blobs, worktree SHA-256 values, and
mtime values. The image SHA-256 is
`1f958d2becc99fdaa390bb61dcb7fdc3940a08625b7506e4c7c4624b92d85f9b`, matching
`payload-build-record.json` and the current image.

## Disposition

The raw matrix and input identity were preserved before ACK. ACK clears only
the finished job record. This boot matrix does not close the full SLUB SMP
Miri gate or establish live SMP/IRQ/hotplug or complete RCU offline behavior.
