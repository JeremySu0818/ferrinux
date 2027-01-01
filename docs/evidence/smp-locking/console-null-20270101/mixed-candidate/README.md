# Mixed null-console candidate — 2027-01-01

Job `f049dfdd1ddd` exited `0` on HEAD `266ce705…`.  The build log, xtask
record, verified image metadata, and exact staged patch are preserved here.

- Image: `858d910661bfed1980aa5b2bd6ea4cc9807b00980c5d99305374893f682b7d58`.
- Staged patch SHA256: `fa325ef38567da8cafd48694ab04bd90555c71017f8013c11006cdf0f3b5d3a6`.
- `xtask verify` passed; see `verify.log`.

Both mixed orders now reach orderly shutdown with the serial banner/report and
init completion records matching the reference after timestamp normalization.
Single `console=null` and empty `console=` retain QEMU exit `99` without an init
marker, matching the reference’s no-console behavior.  The normal devname
control also passes.

The first unpaused mixed-B capture was short and lacked the later serial
records.  Three subsequent unpaused captures and a paused GDB capture all contain
the complete records, so that capture is retained as a transient anomaly rather
than used to claim a deterministic producer gap.  Final workspace and Q35 gates
remain.
