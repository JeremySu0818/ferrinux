# Serialized AP SLUB handoff — 2026-12-29

Base implementation: `a88f01fa08b5b985d4f86b49881303220490d6e8`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Scope and distinguishing sequence

This unit preserves the final online target through the control-CPU/BP walk,
models AP STARTING separately from online-mask publication, and connects those
operations to the payload's serialized AP bring-up. The payload now owns one
`Mb9Zonelist` through SLUB initialization and the AP callback walk. Secondary
possible CPUs start offline in the payload-only `slub_boot_state()` constructor;
the all-online `SlubState::new()` differential fixture is unchanged.

For CPU 1 with final target `CPUHP_ONLINE` (235), the required sequence is:
BP walk to state 83 with target 235 and mask offline; AP STARTING to state 141
with the mask still offline; mask publication; then the later online range to
state 235. A constructor-only change leaves the mask offline. A mask-only
change leaves the CPUHP state inconsistent. The new regressions cover target
preservation, no-fail continuation after an AP STARTING callback error,
idempotent publication, and rollback with the original error retained.

## Verification

- `cpuhp_up_tests`: **7/7 passed** (five existing tests plus two AP regressions).
- Complete SLUB debug and release suites: **342/342 each**, 0 failed, 0 ignored.
- Combined workspace debug and release: **2,061/2,061 each** in 359 result
  blocks, 0 failed, 0 ignored. The debug log is
  `workspace-debug-final.log.gz`; the release output is
  `workspace-release-final.log`.
- Formatting and Clippy pass for SLUB and the payload crate.
- Payload build and `xtask verify` pass. Image SHA-256:
  `1f958d2becc99fdaa390bb61dcb7fdc3940a08625b7506e4c7c4624b92d85f9b`.
  See `payload-build-record.json`, `payload-hashes.txt`, and
  `payload-verify.log`.
- QEMU job `0ffb6e04dafa` passed **20/20 DIFF-PASS** with eight first-attempt
  boots and no retries, and was ACKed after raw review. Four regular-boot
  metadata condition checks remain explicitly skipped. Evidence:
  `../qemu-ap-handoff-20261229/README.md`.

`host-logs.tar.gz` preserves the focused, SLUB, lint, workspace, and failed
compile-check logs and was verified byte-for-byte after archiving.

## Remaining boundaries

The full 149-test SLUB SMP Miri group has not passed and remains unlaunched
because safe memory headroom is insufficient. RCU offline callback ownership,
barrier/entrain state, live scheduler/IRQ execution, and live CPU hotplug remain
open. This is a bounded AP SLUB handoff, not complete AP/RCU online integration
or whole-rewrite closure.
