# Root-window payload verification

- Milestone: `e820-resource-array-root-window-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `f045d85514af331a17f78186a0da148a8546f06f309d82984ef672edf0111c94`.
- Build record: `dist/build-record-e820-resource-array-root-window-20270101.json`; its image hash matches the file at inspection.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-root-window-20270101 --record build-record-e820-resource-array-root-window-20270101.json`.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-root-window-build.log` and `payload-root-window-verify.log`.

Regular 4096 MiB boot job `97a405e45d44` failed on this immutable image at the pre-scan PCI-enumeration gate (QEMU timeout); see `focused-current/assessment.md` and the exact census diagnosis in `focused-current/early-probe/`. A traversal-census fix is staged with host regressions; no passing focused or matrix result is claimed for the old image. The reference census is in `root-window-census/`; earlier failed boot evidence remains in `focused-final/` and `focused-repaired/`.
