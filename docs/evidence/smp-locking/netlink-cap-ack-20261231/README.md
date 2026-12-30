# Netlink `NETLINK_CAP_ACK` — 2026-12-31

Status: the bounded CAP_ACK option and error-ACK capping are implemented in the
live userspace netlink path. Focused tests, the full workspace gate, image
verification, the complete live differential, and the Q35 matrix pass. This
does not claim EXT_ACK, general socket/sysfs, allocation-failure, or SMP parity;
active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `netlink_setsockopt` maps option 10 to `NETLINK_F_CAP_ACK` after the
common unsigned-int import (`net/netlink/af_netlink.c:1678-1751`). Zero clears
the flag, nonzero sets it, and a short input imports zero and succeeds.
`netlink_getsockopt` requires a four-byte input length and returns the flag;
the outer getsockopt path writes `optlen` back after the callback, including a
data fault (`af_netlink.c:1754-1828`, `net/socket.c:2440-2514`).

`netlink_ack` appends the original request only for an error when CAP_ACK is
clear. Otherwise it sets `NLM_F_CAPPED` and contains only the 16-byte request
header (`af_netlink.c:2507-2566`). Success is already capped. EXT_ACK TLVs are
a separate operation and are not implemented by this unit.

The previous Rust record had no CAP_ACK state, option 10 returned
`ENOPROTOOPT`, and `netlink_ack` capped only successful replies. The scratch
probe uses the existing 2,024-byte payload error case. Linux returns a 36-byte
error ACK with `NLM_F_CAPPED` when enabled and a 2,060-byte uncapped ACK after
clearing it. The old Rust image rejects the option and returns the uncapped
2,060-byte reply in both cases. The baseline also covers initial/get state,
nonzero and negative normalization, short set/get, bad pointers, and negative
lengths.

## Implementation

- `UserNetlinkSocket` carries an independent `cap_ack` boolean. `user_setsockopt`
  applies the common value normalization without allocating group storage;
  `user_netlink_flag` reads it through the bounded `SOL_NETLINK` path.
- `InitSyscallSink::get_socket_option` handles CAP_ACK with the pinned short
  length error, four-byte value copy, and required-length write-back after a
  data fault. The existing set path supplies zero for short input and imports
  four bytes only when available.
- `netlink_ack` looks up the sender's flag and caps both successful and error
  replies when enabled, setting `NLM_F_CAPPED`; clearing it restores the full
  error payload. Allocation failure and queue behavior are unchanged.
- Focused regressions cover valbool transitions, wrong levels/options, no
  group-allocation side effect, and exact 36-byte capped versus 2,060-byte
  uncapped error replies.

## Verification state

- Focused net-core `userspace_uevent`: **55/55 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
  Net-core Clippy and rustfmt pass.
- The preserved pre-change comparison is intentionally `DIFF-FAIL`; it records
  the option rejections and the uncapped error ACK under `before/`.
- Workspace job `2842cb2b5763` exited `0`: **2,380 passed, 0 failed, 0 ignored**
  across 392 result groups, with `Exit 0`. `RUN-workspace.log.gz`,
  `workspace-inputs.txt`, and `workspace-job.log` preserve the raw result and
  its HEAD/pin/staged-input identity.
- Target `kernel-x86-64` Clippy passes with the payload's existing warnings;
  `clippy-target.log` preserves the diagnostics.
- Build job `b98eafbce502` exited `0` and produced image
  `dac90fee29254b5961b697e1c88d58ce6136de0b31b02a86c6879d37ce1eeeb0`.
  `build.log`, `build-record.json`, and `build-inputs.txt` preserve the build;
  `verify.log` records successful `xtask verify`.
- The complete normalized reference/candidate transcript is **DIFF-PASS** at
  **811 bytes per side**, including the 36-byte capped and 2,060-byte uncapped
  error ACKs. `comparison.txt` and the raw logs preserve the exact comparison;
  the pre-change comparison is intentionally `DIFF-FAIL` under `before/`.
- Matrix job `4e84855d8fe0` exited `0`: **20/20 DIFF-PASS**. All eight final
  boots reached the completion sentinel and every metadata file names image
  `dac90fee…`; every boot succeeded on attempt 1 with no retries.
  `matrix-job.log`, `matrix-attempts.txt`, `matrix-inputs.txt`, and
  `matrix-logs.tar.gz` preserve the comparisons, attempts, raw logs, and image
  identity.

## Reproduction

```sh
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
python3 docs/evidence/smp-locking/netlink-cap-ack-20261231/compare_cap_ack.py \
  docs/evidence/smp-locking/netlink-cap-ack-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-cap-ack-20261231/before/rust.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers CAP_ACK option state/get and the existing error-ACK caller
only. EXT_ACK TLVs, other netlink flags and delivery semantics, general socket
families/options and sysfs, allocation-failure and vmalloc fallback, partial
user-copy faults, listener RCU/teardown, randomized CRNG, and the remaining
RCU/IRQ/online/SMP gates stay open.
