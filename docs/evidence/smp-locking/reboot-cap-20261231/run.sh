#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
out=$1
shift
(( $# )) || exit 2
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"
export FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64"
export FERRINUX_QEMU_LOGS="$out"
rustc --edition 2021 --target x86_64-unknown-none -C opt-level=s -C panic=abort -C relocation-model=static -C strip=symbols "$here/reboot.rs" -o "$out/init"
sha256sum "$out/init"
(cd "$out" && printf 'init\n' | cpio -o -H newc --owner=0:0 | gzip -n) > "$out/init.cpio.gz"
for side in "$@"; do
    case "$side" in
        reference) image=../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage ;;
        before|candidate) image=dist/ferrinux-mb1-x86_64.bin ;;
        *) exit 2 ;;
    esac
    set +e
    bash tools/qemu/run_kernel.sh --kernel "$image" --initramfs "$out/init.cpio.gz" \
        --append 'console=ttyS0 panic=-1 norandmaps' --timeout 12 --tag "$side" \
        --marker 'Attempted to kill init!' </dev/null > "$out/$side.runner" 2>&1
    rc=$?
    set -e
    log=$(sed -n 's/^\[run_kernel\] log: *//p' "$out/$side.runner")
    grep '^# qemu_exit=' "$log.meta"
    if [[ $side == before ]]; then
        # Pre-fix: unprivileged reboot(POWER_OFF) shuts down QEMU via isa-debug-exit (99)
        # before RBT= is printed or init exits.
        grep -q '^# qemu_exit=99 ' "$log.meta"
        ! grep -q '^RBT=' "$log"
        echo "before: unauthorized unprivileged shutdown reproduced (qemu_exit=99, no RBT=)"
    else
        [[ $rc -eq 0 ]]
        grep '^RBT=' "$log"
        grep 'Attempted to kill init!' "$log"
        grep '^# qemu_exit=0 ' "$log.meta"
        grep -q 'exitcode=0x00002a00' "$log"
        grep '^RBT=' "$log" | tr -d '\r' | grep -Fx 'RBT=II000000PPPP'
    fi
done
