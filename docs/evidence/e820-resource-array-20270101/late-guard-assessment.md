# Late E820 attachment guard assessment

## Finding and repair

The live late E820 caller inspected `EXTERNAL_RID_BASE + index` records while
computing whether a soft-reserve root was needed. That inspection preceded the
library's exact early-array attachment check. A changed late table length could
therefore read unrelated storage or initialize a root before the late walk was
rejected.

The repair adds `e820::late_soft_root_needed`, which validates capacity and the
exact external region before reading any record. Both `reserve_resources_late`
and the live `f_e820_reserve_resources_late` caller use it. Empty tables retain
their no-op behavior, and invalid/zero-end records retain the pinned late-walk
skip behavior. Regressions cover missing and mismatched attachments, oversized
tables, and the soft-root decision.

## Workspace verification

- Snapshot: 38 staged Rust/tool/test entries, SHA-256
  `f4879a12da1faf9199c97c8a9a504600d9bb6ce75c123745522f44ef93c55cb7`.
- Debug job `203cb906ae9e`: exit `0`, 442 result lines, 2757 passed, 0 failed,
  0 ignored. Raw log: `workspace-ad-late-guard-debug.log.gz`.
- Release job `1b24591125bb`: exit `0`, 442 result lines, 2757 passed, 0 failed,
  0 ignored. Raw log: `workspace-ad-late-guard-release.log`.
- Debug and release normalized target multisets and test-result sequences match
  exactly (442 entries, 423 unique targets).
- Focused E820 reserve/resource-type, PCI probe, ACPI parse/physical-node, and
  resource external/walk tests passed. E820 Clippy passed. Payload host Clippy
  retains the pre-existing `unwinding panics are not supported without std`
  error; see `late-guard-kernel-clippy.log` and do not count it as a pass.

## Payload verification

- Build job `9767fc3b2f70`: exit `0`; raw log `payload-late-guard-build.log`.
- Image: `513c841e0f2a82635c1d152c3f6a0929fbf17b9e596e5e84e7f54e66df1c721d`.
- Uncompressed payload: `cb4735228d5b7ee77798c573b1fe8b10cfdd8da464b2abbfd3e2f90f11d6434f`.
- Build record: `dist/build-record-e820-resource-array-late-guard-20270102.json`;
  all component hashes and sizes match. The build log records a byte-exact image
  round-trip.
- Verification job `79d6a32f2753`: exit `0`; raw log
  `payload-late-guard-verify.log`. The immutable matrix input is
  `/tmp/opencode/root-window-decoder-image-513c841e.bin`.

Full matrix job `d3f7a0d86261` passed 20/20 with one attempt per boot and all
comparisons `DIFF-PASS`; see `matrix-late-guard/assessment.md` and its raw
logs. The earlier `1e3cf2d5…` image and its 20/20 matrix are historical for
this changed snapshot. NPROC reservation geometry, legacy IO producers, full
SMP/RCU/scheduler work, and other subsystem obligations remain open.
