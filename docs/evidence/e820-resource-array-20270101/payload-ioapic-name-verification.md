# IOAPIC name-gate payload verification

- Milestone: `e820-resource-array-ioapic-name-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Source snapshot: 38 staged Rust/tool/test file/object entries, raw snapshot SHA-256 `0fb5be269cce0a7b6431f943e930033cb49923130aef5318275ca4c3121b6007`; no unstaged changes in those paths at build inspection.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `aca5b7fca15c5dc0b3f96fc992ad1ba180b41b1e3bcfe7227393a922a6140d24`.
- Build record: `dist/build-record-e820-resource-array-ioapic-name-20270101.json`; its image, setup, payload, stub, and gzip hashes match the current files at inspection.
- Uncompressed payload SHA-256: `bcb39c32cd289db96cae25a5af3c05e06e664558a8e92e54491edc5770e53950`.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-ioapic-name-20270101 --record build-record-e820-resource-array-ioapic-name-20270101.json`; exit status 0.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-ioapic-name-build.log` and `payload-ioapic-name-verify.log`. The build log retains the existing payload warnings and records a byte-exact image round-trip.
- Workspace gates for the same 38-file snapshot: debug `ee69871c3db2` and release `151ef6cabce7`, each 2757 passed with 0 failures/ignores.

Regular 4096 MiB boot job `d1b945c2d4f3` failed at the stale level-6 IO-window census; see `focused-current/level6-tree/assessment.md`. No focused or matrix result is claimed yet. The preceding image `adcc08d5…` and failed boot `f29d433c038d` remain record-only evidence in `focused-current/decoder-flags-first/` and `focused-current/decoder-flags-ioapic-probe/`. Image verification is format/round-trip verification only, not live boot parity.
