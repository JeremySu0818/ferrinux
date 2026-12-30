# Independent flag-2048 retries

The failed matrix job `18405dbe2813` left a 124-line flag-2048 serial capture
that reached the init marker but omitted the Memory and later kernel lines.
The first matrix attempt also had the permitted TSC `pit-fail` sentinel; its
second attempt produced the truncated capture.  Both raw attempts and all
comparison reports are preserved in `../../matrix-failed-consumed/`.

Two independent boots then used the same image, initramfs, memory, CPU count,
and command line:

```sh
FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
FERRINUX_QEMU_LOGS=/tmp/opencode/initrd-scan-consumed-retry1 \
sh tools/qemu/run_kernel.sh \
  --kernel /home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin \
  --initramfs /home/jeremy/ferrinux-ref/initramfs-test.cpio.gz \
  --tag flag2048 --memory 2048 --smp 4 --timeout 180 \
  --append 'console=ttyS0 panic=-1 ferrinux.meminfo'
```

The second command was identical except for `retry2` in `FERRINUX_QEMU_LOGS`.
Both exited 0 with `qemu_exit=99`, produced 389-line complete logs, reached
`FERRINUX-INIT: done, requesting orderly shutdown`, and contained no
`FERRINUX-PANIC` marker.  Each log has `Memory:`, `Checked W+X mappings`, and
the completion marker.  The raw logs and `.meta` files are
`flag2048-retry1.log` and `flag2048-retry2.log`.

For each retry, `check_meminfo.py`, `check_rcu_window.py`, `check_zonemap.py`,
and `check_cmdline_logbuf.py` all returned DIFF-PASS against
`tests/golden/reference-defconfig-boot.log`; the reports are
`retry1-*.txt` and `retry2-*.txt`.  These independent captures support a
serial-capture retry, not a claim that the failed matrix job passed.

A generic `compare_boot.py` run against that no-flag golden is not applicable:
it reports the intentional `ferrinux.meminfo` append/cmdline difference.  The
reports are retained as `retry1-compare-not-applicable.txt` and
`retry2-compare-not-applicable.txt`; they are not kernel DIFF-FAIL results.
