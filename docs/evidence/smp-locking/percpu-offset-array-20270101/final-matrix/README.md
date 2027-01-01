# Published `__per_cpu_offset` Q35 matrix — 2027-01-01

Job `9f9f10d7125f` exited `0`: **20/20 comparisons passed**, with zero failed
checks. Every one of the eight boots reached the model on attempt 1; there were
no retries.

Tested image:
`6fcd5f98c7d985a5176ab6393a689b5fa1be117b4b0ee2ebd226e100b3edcde2`.
The exact staged and current Rust/tools/tests input SHA256 was
`f36aab4e4e8386f98f98b58d50db9d784992393008b89f09422cb28ccec93740`.
All eight raw logs contain the init completion marker and expected image/QEMU
metadata, with no model panic. Every flag boot also contains `Memory:` and
`Run /init as init process`; the 4096 MiB flag boot has a full 399-line capture.

All 20 comparison reports are `DIFF-PASS`. Raw attempts, runner receipts, logs,
metadata, and comparison reports are preserved in this directory.

This closes only the candidate's 20-check Q35 matrix. Full per-CPU contents,
`this_cpu_off` and new-chunk/population paths, exact NPROC geometry, registry
storage, live SMP/RCU behavior, exact warning rendering, and hotplug reinsertion
remain open.
