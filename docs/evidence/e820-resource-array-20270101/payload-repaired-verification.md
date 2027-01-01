# Repaired payload verification

- Milestone: `e820-resource-array-repaired-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `35150cb36e6ca10815180a7959a21afcfc04707438887d3f2a8de125d689bf8c`.
- Build record: `dist/build-record-e820-resource-array-repaired-20270101.json`; its image hash matches the file at inspection.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-repaired-20270101 --record build-record-e820-resource-array-repaired-20270101.json`.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-repaired-build.log` and `payload-repaired-verify.log`.

Regular 4096 MiB boot job `9148ec79c9f7` failed at the PNP gate; see `focused-repaired/assessment.md`. No remaining focused case or full matrix ran. The earlier image `2134250f…` also failed at the PNP gate; its evidence remains in `focused-final/`. Root-window/physical-node ownership and the independent NPROC DIFF-FAIL remain open.
