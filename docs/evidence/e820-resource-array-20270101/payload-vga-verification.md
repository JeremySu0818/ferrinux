# VGA-endstate payload verification

- Milestone: `e820-resource-array-vga-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `fb6db493fcf67e164d6b6bd72a43d40c48937e8da0457797b53b7e5cc8eaeeef`.
- Build record: `dist/build-record-e820-resource-array-vga-20270101.json`; its image and uncompressed payload hashes match the current files at inspection.
- Uncompressed payload SHA-256: `3cb214162ba136a775291fcdb9ff60cc3dbd756671c12ddb0803d719b09d64e0`.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-vga-20270101 --record build-record-e820-resource-array-vga-20270101.json`.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-vga-build.log` and `payload-vga-verify.log`.
- `vga+` workspace gates for the same 36-file snapshot: debug `8e0dc11d4a1e` and release `c8c2c7eaf2e8`, each 2755 passed with 0 failures/ignores.
- The focused PCI suite passed 27/27, the complete PCI crate passed 54 tests, and PCI Clippy passed.

Regular 4096 MiB boot job `62ea7e89a50b` is running on this immutable image. No focused or matrix result is claimed yet. The preceding image `7f25…` failed at the later endstate gate; its exact `vga+` diagnosis and raw evidence are in `focused-current/corrected-first/` and `focused-current/endstate-probe/`.
