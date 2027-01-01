# Failed initial Q35 matrix — 2027-01-01

Job `f182c676fbdd` exited `1` on HEAD `470503026ec6b8973039e82ecd52f2bb21f6c1db`
with the frozen image SHA256
`d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`.
The staged Rust/tools/tests object IDs are recorded in `tested-inputs.txt` and
were unchanged during the run.

Result: **19/20 DIFF-PASS, 1 DIFF-FAIL**. `reg4096` timed out after 180 seconds
(QEMU exit `124`) with only SeaBIOS output, no Linux banner, and no init
completion marker. The other seven boots completed with the expected image
metadata and exit `99`; all other 19 comparisons passed. The original runner
log is `job-wrapper.log`, the job receipt is `job.json`, and the complete raw
attempt/report set is preserved here. `copy-verification.txt` confirms that
all 46 raw output files are byte-identical to the launcher output.

The focused Rust and reference 4096 MiB controls in `../reg4096-control/`
both completed and passed `DIFF-PASS`; they do not replace this failed attempt.
A separate full-matrix rerun is required before any matrix pass is claimed.
