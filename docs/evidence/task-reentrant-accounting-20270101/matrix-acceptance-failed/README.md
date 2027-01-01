# Acceptance matrix failed on HPET endstate race — 2027-01-01

Job `39e0e02b551b` exited 1. The matrix printed `pass=20 fail=0 (of 20)`, but
`flag512` ended with `final=no-completion-sentinel`; the runner correctly returned
failure. This is not a passing payload gate.

All 20 comparison files were inspected and say DIFF-PASS. The raw `flag512` log
nevertheless contains `FERRINUX-MB5A: PANIC` twice and ends at
`kernel-x86-64/src/main.rs:35134`, followed by the 180-second timeout. It has no
`Run /init` record or init completion sentinel. The other seven raw boots have
the init sentinel. All eight metadata files identify image
`ef68a6180ec3ca9a0c92b86ca7f19368d1c68f7e3578b497c53c2bad5c56010c`, matching
the current image and acceptance build record. The 13 current Rust index blobs
match `workspace-acceptance.log.gz`, with no unstaged Rust changes.

The raw panic is a snapshot race in `f14a_rtc_endstate`: it reads
`F14A_HPET_FIRED` and then reads HPET T1 CFG later. IRQ8 can run between those
reads. A separate paused diagnostic observed `RTC_RETURN fired=1 cfg=0x130`
after reinit and reached the init sentinel, while the failed matrix observed the
opposite ordering and panicked. The failed matrix, all reports, attempts, raw
logs, metadata, and job receipt are preserved here. The diagnostic evidence is
in `../hpet-return-diagnostic/`; neither receipt is a payload acceptance.
