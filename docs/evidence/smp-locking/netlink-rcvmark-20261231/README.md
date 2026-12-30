# Socket `SO_RCVMARK` bounded option state — 2026-12-31

Status: the per-socket boolean and generic set/get routing are implemented in
the live AF_NETLINK socket path. The workspace gate passed 2,391 tests, candidate
image `328130197e53…` passes `xtask verify`, and the complete live differential
is `DIFF-PASS` at 540 bytes per side. Matrix job `3f48ba6866e6` passed 20/20
with no retries. This is an option-state claim only. Mark behavior, general
socket behavior, and SMP parity remain open; active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:133` defines `SO_RCVMARK` as option 75.
`net/core/sock.c:1196-1220` requires a four-byte set input and converts any
nonzero value to one. The set branch at `sock.c:1537-1539` stores `SOCK_RCVMARK`
without a capability check; the get branch at `sock.c:2022-2024` reads the same
flag. The generic get path at `sock.c:1733-1758,2173-2180` copies at most four
bytes and writes the resulting length. Negative lengths fail with `EINVAL`,
short sets fail before reading the value, and short gets copy the requested
prefix.

The baseline probe creates a new AF_NETLINK socket and checks the default,
values 1, 2, 0, and -1, a three-byte set, bad set/get pointers, a two-byte get,
and a negative length. The reference returns default zero and normalizes the
values to 1, 1, 0, 1. The old Rust image returns `-ENOPROTOOPT` for these
operations. `counterexample.md` and `before/` preserve the derivation, probe,
image, and raw logs.

## Implementation

- `UserNetlinkSocket` carries `rcvmark`, initialized false.
- `user_set_socket_option` and `user_socket_option` implement the pinned
  `valbool` state transitions through the existing generic socket-option path.
- The x86 generic set adapter accepts option 75 with the same four-byte import,
  short-length, and fault behavior as the other boolean options. Generic get
  continues to use the existing prefix-copy and `optlen` write-back rules.
- A focused regression covers default state, nonzero normalization, clearing,
  the four-byte result, and invalid level/option handling. The live probe covers
  short set/get, bad pointers, and negative lengths.

## Verification state

- Focused net-core `userspace_uevent`: **66/66 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; logs are preserved beside this file.
- The preserved pre-change comparison is intentionally `DIFF-FAIL` under
  `before/`; a reference self-comparison is `DIFF-PASS` at 540 bytes per side.
- Workspace job `b4b712f89b37` exited `0`: **2,391 passed, 0 failed, 0 ignored**
  across 392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input identity.
- Build job `cd3ad1d7c187` exited `0` and produced image
  `328130197e53edd0baf63fc0506879bbd300e77b0bf5034657bd43d1b26d3822`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log` preserve
  the build and successful image verification. The complete live differential is
  `DIFF-PASS` at 540 bytes per side (`comparison.txt` and raw after-logs).
- Matrix job `3f48ba6866e6` exited `0`: **20/20 DIFF-PASS**, with all eight
  final logs completed on attempt 1 and no retries. Every raw log and metadata
  record identifies the verified image. `matrix-job.log`, `matrix-job.json`,
  `matrix-attempts.txt`, `matrix-inputs.txt`, `matrix-validation.txt`, and
  `matrix-logs.tar.gz` preserve the result and input identity.

## Reproduction

```sh
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
python3 docs/evidence/smp-locking/netlink-rcvmark-20261231/compare_rcvmark.py \
  docs/evidence/smp-locking/netlink-rcvmark-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-rcvmark-20261231/before/rust.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only `SO_RCVMARK` option state and its generic ABI behavior.
Mark behavior, exact receive-memory accounting, general unicast and ACK overflow,
broadcast-send-error returns, blocking waits, allocation failure/vmalloc
fallback, listener RCU/teardown, general socket families and sysfs, randomized
CRNG, and the remaining RCU/IRQ/online/SMP gates stay open.
