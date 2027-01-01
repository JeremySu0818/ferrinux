# Decoder-and-PNP payload verification

- Milestone: `e820-resource-array-decoder-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Source snapshot: 38 staged Rust/tool/test file/object entries, raw snapshot SHA-256 `fb1fd895d68051495f656a20aa19917e6403c466ca196fee4d75a088a0e798c9`; no unstaged changes in those paths at build inspection.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `08172e203197a15b1384c6b0522de46a35c8d0503ff2bb997f54de74e5ab1f3b`.
- Build record: `dist/build-record-e820-resource-array-decoder-20270101.json`; its image, setup, payload, stub, and gzip hashes match the current files at inspection.
- Uncompressed payload SHA-256: `4f8c6b5ca7c97a7f901ed94ad35849e5fe832952b9ad6b032117b1d7b3cd0e87`.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-decoder-20270101 --record build-record-e820-resource-array-decoder-20270101.json`; exit status 0.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-decoder-build.log` and `payload-decoder-verify.log`. The build log retains the existing payload warnings and records a byte-exact image round-trip.
- Workspace gates for the same 38-file snapshot: debug `b40ba995faf5` and release `3c6cf7434241`, each 2757 passed with 0 failures/ignores.
- Focused checks already recorded for this source include PCI, ACPI parser, ACPI resource conversion, driver model, PNP, and touched-crate Clippy runs; they do not replace the live boot gate.

Regular 4096 MiB boot job `d49b2ce034f0` failed at the ACPI root-window gate; see `focused-current/decoder-first/assessment.md`. No focused or matrix result is claimed yet. The image verification is format/round-trip verification only, not live boot parity. The preceding image `fb6d…` failed at the PNP gate and remains record-only evidence.
