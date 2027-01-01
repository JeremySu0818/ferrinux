# Final-label payload verification

- Milestone: `e820-resource-array-final-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `2134250fc52e3b18672a8e85a378ff36155c98a39673ae7906be8b2f9f43d9b0`.
- Build record: `dist/build-record-e820-resource-array-final-20270101.json`; its image hash matches the file at inspection.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-final-20270101 --record build-record-e820-resource-array-final-20270101.json`.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-final-build.log` and `payload-final-verify.log`.

Focused job `c7664f7bb002` failed and is preserved in `focused-final/`: regular 4096 timed out at the PNP model panic, and flag 4096 ended ambiguously without the completion marker. The remaining cases and full matrix did not run. A new image is required after the pending source repairs. The root-window/physical-node mismatch and independent NPROC DIFF-FAIL remain open; payload verification is not boot parity.
