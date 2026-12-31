#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
out=$1
shift
(( $# )) || exit 2
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$out"
export FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64"
export FERRINUX_QEMU_LOGS="$out"
rustc --edition 2021 --target x86_64-unknown-none -C opt-level=s -C panic=abort -C relocation-model=static -C strip=symbols "$here/write.rs" -o "$out/init"
sha256sum "$out/init"
printf abc > "$out/data"
(cd "$out" && printf 'init\ndata\n' | cpio -o -H newc --owner=0:0 | gzip -n) > "$out/init.cpio.gz"
for side in "$@"; do
    case "$side" in
        reference) image=../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage ;;
        before|candidate) image=dist/ferrinux-mb1-x86_64.bin ;;
        *) exit 2 ;;
    esac
    bash tools/qemu/run_kernel.sh --kernel "$image" --initramfs "$out/init.cpio.gz" \
        --append 'console=ttyS0 panic=-1 norandmaps' --timeout 12 --tag "$side" \
        --marker 'Attempted to kill init!' > "$out/$side.runner" 2>&1
    log=$(sed -n 's/^\[run_kernel\] log: *//p' "$out/$side.runner")
    grep '^WTR=' "$log"
    grep 'Attempted to kill init!' "$log"
    grep '^# qemu_exit=0 ' "$log.meta"
    grep -q 'exitcode=0x00002a00' "$log"
    expected=0FBBF0F0B0FFF11
    if [[ $side == before ]]; then
        expected=BBBB000BBBB0F11
    fi
    grep '^WTR=' "$log" | tr -d '\r' | grep -Fx "WTR=$expected"
done
