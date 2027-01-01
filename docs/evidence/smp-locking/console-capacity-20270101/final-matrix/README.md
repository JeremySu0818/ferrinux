# Console command-line capacity Q35 matrix — 2027-01-01

Job `ba181a11f766` exited `0`: **20/20 comparisons passed**, with zero failed
checks. Every one of the eight boots reached the model on attempt 1; there were
no retries.

Tested image:
`a17cfc0b5b41d844a5a3230b47ebfd9ca1aecdb6aeaa489fe6ceacadbe59bccc`.
The exact staged and current Rust/tools/tests input SHA256 was
`86b90580c2f6045950fb0b4b1b8ab02f3f6d0f59542e91dabb6821254136c2cd`.
All eight raw logs contain the init completion marker and expected image/QEMU
metadata, with no model panic. Every flag boot also contains `Memory:` and
`Run /init as init process`.

All 20 comparison reports are `DIFF-PASS`. Raw attempts, runner receipts, logs,
metadata, and comparison reports are preserved in this directory.

This closes only the candidate's 20-check Q35 matrix. Registered-list capacity,
`this_cpu_off`, new-chunk/population paths, exact NPROC geometry, registry
storage, live SMP/RCU behavior, exact warning rendering, `__ro_after_init`
protection, and hotplug reinsertion remain open.
