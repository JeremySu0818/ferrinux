# Published `this_cpu_off` Q35 matrix — 2027-01-01

Job `522f6589b13f` exited `0`: **20/20 comparisons passed**, with zero failed
checks. Every one of the eight boots reached the model on attempt 1; there were
no retries.

Tested image:
`dfc1037fcd8907880b93e9301686921746f9b5603700e512eb335dcdba789b02`.
The exact staged and current Rust/tools/tests input SHA256 was
`3c3d0c3b51c81c462435e57a5454e1dee580ea9413e54bfa60b3b3b667e3e0d4`.
The initramfs SHA256 was
`702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
All eight raw logs contain the init completion marker and expected image/QEMU
metadata, with no model panic. Every flag boot also contains `Memory:` and
`Run /init as init process`; in particular, the 4096 MiB flag boot has the full
398-line capture.

All 20 comparison reports are `DIFF-PASS`. Raw attempts, runner receipts, logs,
metadata, and comparison reports are preserved in this directory. The earlier
failed job `ea442ebdf961` and its truncated 4096 MiB capture remain preserved in
`../failed-matrix/`; the focused fresh reference/Rust probe is in
`../focused-flag4096/`.

This closes only the candidate's 20-check Q35 matrix. Full per-CPU contents,
earlier scheduler transitions, new-chunk and population paths, exact NPROC
geometry, registry storage, live SMP/RCU behavior, exact warning rendering, and
hotplug reinsertion remain open.
