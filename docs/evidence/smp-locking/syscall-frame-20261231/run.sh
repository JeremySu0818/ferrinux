#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=$1
shift
mkdir "$out"
export FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64"
export FERRINUX_QEMU_LOGS="$out"
for side in "$@"; do
    case $side in
        reference) image=../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage ;;
        *) image=dist/ferrinux-mb1-x86_64.bin ;;
    esac
    for call in exit group; do
        rc=0
        bash tools/qemu/run_kernel.sh --kernel "$image" --initramfs "$here/$call.cpio.gz" \
            --append 'console=ttyS0 panic=-1 norandmaps' --timeout 10 --tag "$side-$call" \
            --marker 'Attempted to kill init! exitcode=0x00002a00' > "$out/$side-$call.runner" 2>&1 || rc=$?
        echo "$side $call runner=$rc"
        log=$(sed -n 's/^\[run_kernel\] log: *//p' "$out/$side-$call.runner")
        grep -E '^(STACK|WIDTH)=|Attempted to kill init!' "$log" || true
        grep '^# qemu_exit' "$log.meta"
        if [[ $side != before ]]; then
            test "$rc" = 0
            grep -q '^STACK=OK' "$log"
            grep -q '^WIDTH=OK' "$log"
            grep -q 'Kernel panic - not syncing: Attempted to kill init! exitcode=0x00002a00' "$log"
            grep -q '^# qemu_exit=0 ' "$log.meta"
        fi
    done
done
