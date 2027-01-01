# Traversal-fix payload verification

- Milestone: `e820-resource-array-traversal-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `031165619f0f86f2f8891f3eaeadad18bc30dbda1b1f56e05242efc96dc39bab`.
- Build record: `dist/build-record-e820-resource-array-traversal-20270101.json`; its image and uncompressed payload hashes match the current files at inspection.
- Uncompressed payload SHA-256: `996ca7a5856beb75e3cfd706ec2f348cc4d6821432d61a00fa783d6e2b116201`.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-traversal-20270101 --record build-record-e820-resource-array-traversal-20270101.json`.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-traversal-build.log` and `payload-traversal-verify.log`.
- First-snapshot workspace jobs `c973308e3b89` and `bba75d3ac3b0` passed 2753 tests each but were invalidated by the later multi-level differential finding. Corrected debug job `f8e99dff64a5` passed 2754 tests; its matching release is pending.

Regular 4096 MiB boot job `5d776c1e9ba2` failed with launcher exit 3 and QEMU 124 at the pre-scan gate; see `focused-current/traversal-first/`. The first census implementation and image `031165…` are record-only, not closure evidence. No focused or matrix result is claimed for that image. A new payload from the corrected snapshot is pending. The earlier image `f045d855…` failed at the same gate; its raw evidence and exact diagnosis remain in `focused-current/`.
