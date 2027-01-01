# Level-6 IO census payload verification

- Milestone: `e820-resource-array-level6-census-20270101`.
- Ferrinux HEAD: `672c58d8e406dd95c5234831537cada3e89f4307` (implementation remains uncommitted).
- Pinned reference: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- Source snapshot: 38 staged Rust/tool/test file/object entries, raw snapshot SHA-256 `170ec141baf71d364a0e4ea604521f875b0d21f6a9f1e935ab8c28e354878b15`; no unstaged changes in those paths at build inspection.
- Image: `dist/ferrinux-mb1-x86_64.bin`.
- Image SHA-256: `1e3cf2d58b63520149276275deeb8b17821c49afff4368b5eaf0280fa43c3f29`.
- Build record: `dist/build-record-e820-resource-array-level6-census-20270101.json`; its image, setup, payload, stub, and gzip hashes match the current files at inspection.
- Uncompressed payload SHA-256: `73f1e8c3a04aea5afcb5af8e1859a1009beb89a07b10c65992130d3b331367a0`.
- Build command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- build --milestone e820-resource-array-level6-census-20270101 --record build-record-e820-resource-array-level6-census-20270101.json`; exit status 0.
- Verification command: `CARGO_BUILD_JOBS=24 cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`; exit status 0.
- Raw logs: `payload-level6-census-build.log` and `payload-level6-census-verify.log`. The build log retains the existing payload warnings and records a byte-exact image round-trip.
- Workspace gates for the same 38-file snapshot: debug `c7800c485319` and release `77b4f46515a2`, each 2757 passed with 0 failures/ignores.

Regular 4096 MiB boot job `c5dc2293d662` passed RAN-TO-END/QEMU 99; see `focused-current/level6-census-pass/assessment.md`. The full 20-check matrix job `acd452d017f2` failed 19/20 with only `reg512` lacking a completion sentinel; see `matrix-level6-census-failed/assessment.md`. Focused 512 MiB reproduction `62d82e6df6d3` passed DIFF-PASS; full matrix rerun job `80c83489dcc9` passed 20/20 with all comparisons DIFF-PASS; see `matrix-level6-census-retry/assessment.md`. The preceding image `aca5b7fc…` and failed boot `d1b945c2d4f3` remain record-only evidence in `focused-current/ioapic-name-first/` and `focused-current/level6-tree/`. Image verification is format/round-trip verification only, not live boot parity. The subsequent late-attachment guard snapshot passed debug `203cb906ae9e` and release `1b24591125bb`; its new payload image, verification, and boot matrix remain pending, so the image and boot results above are historical for the earlier snapshot.

## Late attachment guard payload

- Build job `9767fc3b2f70` exited `0`; see `payload-late-guard-build.log` and
  `dist/build-record-e820-resource-array-late-guard-20270102.json`. The new
  image SHA-256 is `513c841e0f2a82635c1d152c3f6a0929fbf17b9e596e5e84e7f54e66df1c721d`;
  the uncompressed payload SHA-256 is `cb4735228d5b7ee77798c573b1fe8b10cfdd8da464b2abbfd3e2f90f11d6434f`.
  All build-record component hashes and sizes match, and the build log records
  a byte-exact image round-trip.
- Image verification job `79d6a32f2753` exited `0`; see
  `payload-late-guard-verify.log`. The immutable verification input was
  `/tmp/opencode/root-window-decoder-image-513c841e.bin` with the same hash.
- Full matrix job `d3f7a0d86261` passed 20/20 on that immutable image; see
  `matrix-late-guard/assessment.md`. The earlier image and matrix remain
  historical.
