# Failed final Q35 attempt — 2027-01-01

Job `11bdf2af399f` exited `1`: **19/20 comparisons passed**. The only failed
comparison is `cmp-reg-512.txt` (`DIFF-FAIL`). The `reg512` runner timed out
after 180 seconds before the Linux banner or init completion marker; its raw
log has only the firmware `Booting from ROM..` capture. The other seven boots
reached the model on attempt 1, and the other 19 comparisons are `DIFF-PASS`.

Tested image:
`98b6ab5f50ce6c0303f8b69fc9aff42655101b5d20edc6988571a3890e611736`.
The staged and current Rust/tools/tests input SHA256 was
`25f45eb65ec6f2fb6817e751e44f220f1b143f8a41aef7951312c63db601515b`.
All raw logs, metadata, runner receipts, and comparison reports are preserved
here. The timeout is a pre-kernel capture, not evidence of a per-CPU resolver
failure. Separate fresh 512 MiB regular and flag controls in `../512-probe/`
and `../flag512-probe/` passed; a fresh full-matrix rerun is still required.
