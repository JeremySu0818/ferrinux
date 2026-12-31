#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
for call in exit group; do
    rustc --edition 2021 --target x86_64-unknown-none --cfg "$call" -C opt-level=s -C panic=abort -C relocation-model=static -C link-arg=-Ttext=0x401000 -C strip=symbols "$here/frame.rs" -o "$work/init"
    (cd "$work" && printf 'init\n' | cpio -o -H newc --owner=0:0 | gzip -n) > "$here/$call.cpio.gz"
done
