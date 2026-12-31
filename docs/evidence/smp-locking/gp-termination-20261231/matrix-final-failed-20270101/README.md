# Failed final Q35 matrix attempt

Job `5a45bd68a3eb` exited 1 with **18/20 checks passing**. The two failures are
both on the 256 MiB `ferrinux.meminfo` boot:

- `cmp-flag-256-check_meminfo.txt`: replacement `Memory::` line not found.
- `cmp-flag-256-check_rcu_window.txt`: missing replacement `Memory:` delimiter.

The raw `flag-256.log` has 124 lines and ends the kernel record stream at
`..TIMER`, followed only by the initramfs start/uname/done lines. The image is
`c2cf1deb5f3e89ab51db64a840c71b6707a8b1490fe3f1f0947c6e98d0bd1dcd`; the
runner reached `isa-debug-exit`, so this is not a timeout or a missing
completion marker. All other matrix checks passed. The complete output,
comparisons, attempts, raw logs, metadata, and job record are retained here.

This attempt is preserved without assigning a cause. The next step is an
unchanged-image focused 256 MiB reproduction and comparison with the previous
`d804d0a5…` boot, not a retry that hides the failure.
