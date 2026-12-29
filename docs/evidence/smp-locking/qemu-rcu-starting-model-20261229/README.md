# QEMU matrix for corrected RCU starting model — 2026-12-29

Job `49191c863a46` passed with exit `0`, ended at `1798548297.9519613`, and
its completion notice was delivered. The matrix reports **20/20 DIFF-PASS**.

- Eight boots (`reg` and `flag` at 256, 512, 2048, and 4096 MiB) each reached
  the model on the first attempt; there were no retries.
- All eight raw boot logs contain exactly one
  `FERRINUX-INIT: done, requesting orderly shutdown` sentinel and no panic,
  `FERRINUX-PANIC-MODEL`, or `pit-fail` marker. Each reports
  `smp: Brought up 1 node, 4 CPUs`.
- All eight runner receipts say `RAN-TO-END (isa-debug-exit)` and name the same
  kernel path: `/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin`.
- All 20 comparison files are present and report `DIFF-PASS`. The four
  regular-boot condition-equivalence checks are explicitly `SKIPPED` because
  replacement `.meta` files were not supplied; this is not full metadata
  coverage.

The complete 37-file matrix is preserved in `matrix-raw.tar.gz`; the original
runner output is `runner.log`. `qemu-input-identity.txt` records the tested
source and image identity.

## Tested input identity

The job used a live snapshot with base HEAD
`6e0c5791b32a6427fc58ed600a0bcc16addddbfb`; current main HEAD and reference
HEAD remain that base and pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
The tested Rust content is the corrected nine-file `cpu_started`/`beenonline`
model, unchanged since the focused Miri input manifest. The image SHA-256 is
`3a86f1e300cb1585e7a9f2941f1ad119c7cfcd52504498d82c6a3ae9b8f1691c`, matching
`payload-build-record.json` and the current file. No unstaged or untracked Rust,
`tools`, or `tests` inputs are present.

## Disposition

The raw matrix and input identity were preserved before ACK. ACK clears only
the finished job record. This boot matrix does not close the full SLUB SMP
Miri gate or establish live SMP/IRQ/hotplug, complete AP/RCU offline/online, or
whole-rewrite behavior.
