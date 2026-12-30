# Netlink `NETLINK_EXT_ACK` for oversized uevents — 2026-12-31

Status: the bounded EXT_ACK option and the pinned oversized-uevent error TLV are
implemented in the live userspace netlink path. Focused tests, the full
workspace gate, image verification, the complete live differential, and the Q35
matrix pass. This does not claim general EXT_ACK, other extended-error producers,
general socket/sysfs, allocation-failure, or SMP parity; active `smp` remains
`recheck`.

## Source-derived contract and counterexample

Pinned `netlink_setsockopt` maps option 11 to `NETLINK_F_EXT_ACK` using the same
common value import as CAP_ACK (`net/netlink/af_netlink.c:1678-1751`). Get uses
the same four-byte flag record and outer `optlen` write-back rules
(`af_netlink.c:1754-1828`, `net/socket.c:2440-2514`).

The real producer is `uevent_net_broadcast`: when the sequence suffix would
exceed `UEVENT_BUFFER_SIZE`, it calls `NL_SET_ERR_MSG(extack,
"uevent message too big")` and returns `-EINVAL` (`lib/kobject_uevent.c:699-718`).
`netlink_ack` then adds `NLM_F_ACK_TLVS` and an `NLMSGERR_ATTR_MSG` attribute
containing that string (`af_netlink.c:2196-2256,2507-2566`). CAP_ACK independently
controls whether the original request payload is present.

The scratch probe covers four transitions with the existing 2,024-byte payload
error request and a non-aligned 2,025-byte control:

- EXT_ACK only: 2,088 bytes, flags `0x200`, original payload followed by a
  27-byte TLV and one zero padding byte at offset 2060.
- CAP_ACK + EXT_ACK: 64 bytes, flags `0x300`, no original payload, and the same
  TLV at offset 36.
- CAP_ACK only: the existing 36-byte capped ACK with flags `0x100` and no TLV.
- Non-aligned EXT_ACK-only control: 2,092 bytes with the TLV at offset 2064 after
  three zero padding bytes.

The old Rust image rejects EXT_ACK and returns 2,060 bytes without a TLV for the
first case and 36 bytes without a TLV for the second. The baseline also covers
option normalization, short set/get, bad pointers, and negative lengths.

## Implementation

- `UserNetlinkSocket` carries independent `cap_ack` and `ext_ack` booleans.
  `user_setsockopt` and `user_netlink_flag` handle both options without group
  allocation; the syscall get path shares the pinned flag length/fault rules.
- `user_sendmsg_scattered` attaches `UEVENT_EXT_MSG` only to the `EINVAL` return
  from `append_uevent_seqnum_from`, whose pinned size-check branch produces the
  oversized-uevent error. Other errors carry no extended message.
- `netlink_ack` computes the aligned `NLMSGERR_ATTR_MSG` record only when the
  sender enabled EXT_ACK and that producer message is present. It sets
  `NLM_F_ACK_TLVS`, includes the TLV in the owned reply length, and writes the
  string and zero padding after the aligned original payload or capped header.
  Non-aligned requests are padded before the TLV, matching `nlmsg_append`.
  CAP_ACK behavior and allocation/queue failure ordering are unchanged.
- Focused regressions cover option normalization, no group-allocation side
  effect, exact 2,088-byte EXT-only and 64-byte combined replies, and the
  36-byte CAP-only control.

## Verification state

- Focused net-core `userspace_uevent`: **57/57 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
  Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; `clippy-target.log` preserves target diagnostics.
- The preserved pre-change comparison is intentionally `DIFF-FAIL` under
  `before/`, including the missing TLVs and option rejections.
- The initial workspace job `6da839d7e22a` and second job `0a8fd3cd45a3` each
  passed 2,382 tests but used superseded snapshots; both are preserved under
  `superseded/` and are not final evidence. The alignment-correct workspace job
  `8d10d3495ad8` exited `0`: **2,382 passed, 0 failed, 0 ignored** across 392
  result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the final raw result and its HEAD/pin/staged-input
  identity.
- Build job `7c72cc6e76f8` exited `0` and produced image
  `ab13d11c5eefa35799a75c2c9fed2a0f6e738c6423affedbf9a019073d41485e`.
  `build.log`, `build-record.json`, and `build-inputs.txt` preserve the build;
  `verify.log` records successful `xtask verify`.
- The complete four-scenario normalized reference/candidate transcript is
  **DIFF-PASS** at **1,517 bytes per side**, including the non-aligned TLV case.
  `comparison.txt` and the raw logs preserve the exact comparison; the
  pre-change comparison is intentionally `DIFF-FAIL` under `before/`.
- Matrix job `c6f42b59dc15` exited `0`: **20/20 DIFF-PASS**. All eight final
  boots reached the completion sentinel and every metadata file names image
  `ab13d11c…`; every boot succeeded on attempt 1 with no retries.
  `matrix-job.log`, `matrix-attempts.txt`, `matrix-inputs.txt`, and
  `matrix-logs.tar.gz` preserve the comparisons, attempts, raw logs, and image
  identity.

## Reproduction

```sh
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
python3 docs/evidence/smp-locking/netlink-ext-ack-20261231/compare_ext_ack.py \
  docs/evidence/smp-locking/netlink-ext-ack-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-ext-ack-20261231/before/rust.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only the pinned oversized-uevent extended-error producer and
its TLV. Other extended-error producers and TLV types, general EXT_ACK behavior,
other netlink flags, socket families/options and sysfs, allocation-failure and
vmalloc fallback, partial user-copy faults, listener RCU/teardown, randomized
CRNG, and the remaining RCU/IRQ/online/SMP gates stay open.
