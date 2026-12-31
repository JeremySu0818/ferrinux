#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
out=$1
(( $# >= 2 )) || exit 2
source_dir=$(cd "$(dirname "$0")" && pwd)
mkdir "$out"
export FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64"
export FERRINUX_QEMU_LOGS="$out"
rustc --edition 2021 --target x86_64-unknown-none -C opt-level=s -C panic=abort -C relocation-model=static -C link-arg=-Ttext=0x401000 -C strip=symbols "$source_dir/validate.rs" -o "$out/init"
readelf -lW "$out/init"
(cd "$out" && printf 'init\n' | cpio -o -H newc --owner=0:0 | gzip -n) > "$out/pages.cpio.gz"
shift
for side in "$@"; do
    case $side in
        reference) image=../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage ;;
        candidate) image=dist/ferrinux-mb1-x86_64.bin ;;
        *) exit 2 ;;
    esac
    bash tools/qemu/run_kernel.sh --kernel "$image" --initramfs "$out/pages.cpio.gz" \
        --append 'console=ttyS0 panic=-1 norandmaps' --timeout 12 --tag "$side" \
        --marker 'Attempted to kill init! exitcode=0x00002a00' > "$out/$side.runner" 2>&1
    log=$(sed -n 's/^\[run_kernel\] log: *//p' "$out/$side.runner")
    grep '^PAGES=OK' "$log"
    grep 'Attempted to kill init! exitcode=0x00002a00' "$log"
    grep '^# qemu_exit=0 ' "$log.meta"
done
