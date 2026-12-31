#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
out=$1
mkdir "$out"
export FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64"
export FERRINUX_QEMU_LOGS="$out"
for name in scatter recv; do
    probe=docs/evidence/smp-locking/netlink-$name-20261231
    gzip -dc "$probe/reference.log.gz" > "$out/$name-reference.log"
    sha256sum "$probe/probe-initramfs.cpio.gz"
    bash tools/qemu/run_kernel.sh --kernel dist/ferrinux-mb1-x86_64.bin \
        --initramfs "$probe/probe-initramfs.cpio.gz" --append 'console=ttyS0 panic=-1 nokaslr' \
        --timeout 15 --tag "$name" --marker 'NETLINK-PROBE:done' > "$out/$name.runner" 2>&1
    log=$(sed -n 's/^\[run_kernel\] log: *//p' "$out/$name.runner")
    python3 "$probe/compare.py" "$out/$name-reference.log" "$log"
done
