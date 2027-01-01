# Root-flag gate payload verification

- Milestone: `e820-resource-array-decoder-flags-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Source snapshot: 38 staged Rust/tool/test file/object entries, raw snapshot SHA-256 `00a160c4d9e9821034a71136a4a004b1fb721d00df41763f624eb1d1995abcd5`; no unstaged changes in those paths at build inspection.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `adcc08d5e7693ffeac43d2684879e0a7d493a3106e5129cbd6d649088965b56d`.
- Build record: `dist/build-record-e820-resource-array-decoder-flags-20270101.json`; its image, setup, payload, stub, and gzip hashes match the current files at inspection.
- Uncompressed payload SHA-256: `0ef66160ac131cfdecb172af460919a00377550c2764ca0d673696359f450716`.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-decoder-flags-20270101 --record build-record-e820-resource-array-decoder-flags-20270101.json`; exit status 0.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-decoder-flags-build.log` and `payload-decoder-flags-verify.log`. The build log retains the existing payload warnings and records a byte-exact image round-trip.
- Workspace gates for the same 38-file snapshot: debug `8032d5d8af0c` and release `92b8defafc4f`, each 2757 passed with 0 failures/ignores.

Regular 4096 MiB boot job `f29d433c038d` failed at IOAPIC name-length validation within the PNP window; see `focused-current/decoder-flags-ioapic-probe/assessment.md`. No focused or matrix result is claimed yet. The preceding image `08172e…` and failed boot `d49b2ce034f0` remain record-only evidence in `focused-current/decoder-first/`. Image verification is format/round-trip verification only, not live boot parity.
