# Failed Q35 matrix rerun — 2027-01-01

Job `2b2dad8e4a45` exited `1` on HEAD `470503026ec6b8973039e82ecd52f2bb21f6c1db`
with image SHA256
`d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`.
The staged Rust/tools/tests object IDs are in `tested-inputs.txt` and were
unchanged during the run.

Result: **16/20 DIFF-PASS, 4 DIFF-FAIL**. `flag512` timed out after 180 seconds
(QEMU exit `124`) with only SeaBIOS output, no Linux banner, and no init
completion marker. Its four specialized comparisons failed because the
replacement stream was empty. `reg4096` and the other seven boots completed
with the expected image metadata and exit `99`; the other 16 comparisons passed.
The original runner log is `job-wrapper.log`, the job receipt is `job.json`, and
all 46 raw output files are preserved here. `copy-verification.txt` confirms
byte identity with the launcher output.

This is the second full-matrix attempt with a different pre-kernel timeout case
(the initial attempt failed at `reg4096`). Focused controls and any further
matrix attempt must be evaluated independently; neither failure is erased or
reclassified as a pass.
