# Corrected traversal payload verification

- Milestone: `e820-resource-array-corrected-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `7f25c924372c39cc8767d63412734623fb891269c01baa0ccf6ae581f7de64da`.
- Build record: `dist/build-record-e820-resource-array-corrected-20270101.json`; its image and uncompressed payload hashes match the current files at inspection.
- Uncompressed payload SHA-256: `3b2cefba1f62bc00b23dd18a13ee70df3fb23808cd81ce01a667d47e322545a7`.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-corrected-20270101 --record build-record-e820-resource-array-corrected-20270101.json`.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-corrected-build.log` and `payload-corrected-verify.log`.
- Corrected workspace gates for the same 36-file snapshot: debug `f8e99dff64a5` and release `79e741577f9c`, each 2754 passed with 0 failures/ignores.
- The corrected production helper and discriminating regression also pass the 100-tree multi-level differential probe and isolated resource suites.

Regular 4096 MiB boot job `81a1bd6a19df` is running on this immutable image. No focused or matrix result is claimed yet. The first implementation and image `031165…` are invalidated and record-only; its failed boot evidence is in `focused-current/traversal-first/`.
