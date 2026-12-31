# Exact set-ID user-#GP differential

The probe used the preserved
`auxv-probe-setuid-norandmaps.cpio.gz` fixture on Q35 with
`console=ttyS0 panic=-1 norandmaps`. Job `abb957b68ec7` passed with exit 0;
both guest runners reported `RAN-TO-END (guest orderly shutdown)`.

The candidate now emits the pinned `traps: ` prefix, the same instruction
pointer, error code, file/VMA suffix, init panic text and exit code. The
reference and candidate panic lines are both:

```
Kernel panic - not syncing: Attempted to kill init! exitcode=0x0000000b
```

The complete result is **DIFF-FAIL for full parity**, not a pass: the candidate
fault SP is `0x7fffffffee00` versus the reference `0x7fffffffedc0`, and the
reference CPU/call-trace/register-dump records are absent from the candidate.
Core-dump generation, CLI/STI fixup, and general VMA replacement/merging remain
open. `differential.json` records the exact lines and remaining gaps; raw logs,
metadata, runner output, and the job record are retained in this directory.
