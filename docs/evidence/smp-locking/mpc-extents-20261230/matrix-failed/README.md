# Failed matrix capture — 2026-12-30

Job `ef27cb2c52aa` exited 1 on image `b5ccf12b…` with 18/20 checks passing.
Only `flag-512 check_meminfo` and `flag-512 check_rcu_window` failed.  The raw
`flag-512.log` has 124 lines and jumps from the early APIC/timer window directly
to `FERRINUX-INIT`; it lacks the expected `Memory::` line and most intermediate
boot records.  Its metadata records QEMU exit 99 and the completion marker, so
the runner's reached-model check did not detect the truncated capture.

The normal ACPI boot path returns before the changed MPC parser helper, and the
other 18 checks pass.  An independent 512 MiB boot on the same image produced a
complete 389-line log with the expected `Memory::` line and orderly shutdown;
its raw log and metadata are in `diagnostic/`.  This confirms a capture
truncation failure, not a memory-accounting regression or a permitted PIT retry.
The complete failed matrix output is in `raw/`; no result is hidden or
normalized.  The subsequent lint-corrected full matrix job `56ce9e17e48c`
passed 20/20 on image `2aa7e4f9…`; this capture failure remains preserved.
