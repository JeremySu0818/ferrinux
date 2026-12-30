# Socket `SO_NOFCS` bounded option state — 2026-12-31

Status: the per-socket boolean and generic set/get routing are implemented in
the live AF_NETLINK socket path. The workspace gate passed 2,390 tests, image
`305fe2c0…` passes `xtask verify`, and the complete live differential is
`DIFF-PASS` at 536 bytes per side. Matrix job `00c495a58677` passed 20/20 with
no retries. This is an option-state claim only. FCS behavior, general socket
behavior, and SMP parity remain open; active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:68` defines `SO_NOFCS` as option 43.
`net/core/sock.c:1196-1220` requires a four-byte set input and converts any
nonzero value to one. The set branch at `sock.c:1553-1555` stores `SOCK_NOFCS`
without a capability check; the get branch at `sock.c:2044-2046` reads the same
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

- `UserNetlinkSocket` carries `nofcs`, initialized false.
- `user_set_socket_option` and `user_socket_option` implement the pinned
  `valbool` state transitions through the existing generic socket-option path.
- The x86 generic set adapter accepts option 43 with the same four-byte import,
  short-length, and fault behavior as the other boolean options. Generic get
  continues to use the existing prefix-copy and `optlen` write-back rules.
- A focused regression covers default state, nonzero normalization, clearing,
  the four-byte result, and invalid level/option handling. The live probe covers
  short set/get, bad pointers, and negative lengths.

## Verification state

- Focused net-core `userspace_uevent`: **65/65 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; logs are preserved beside this file.
- The preserved pre-change comparison is intentionally `DIFF-FAIL` under
  `before/`; a reference self-comparison is `DIFF-PASS` at 536 bytes per side.
- Workspace job `7c643b17e8cc` exited `0`: **2,390 passed, 0 failed, 0 ignored**
  across 392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input identity.
  A full release workspace run also passed 2,390 tests (`workspace-release-full.log`).
- Build job `5075e8a817ac` exited `0` and produced image
  `305fe2c06f560a690010aa7cb4ec2e8ffe2da3585b8a2a8d4101118b1f28691b`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log` preserve
  the build and successful image verification. The complete live differential
  is `DIFF-PASS` at 536 bytes per side (`comparison.txt` and raw after-logs).
  Matrix job `00c495a58677` exited `0`: **20/20 DIFF-PASS**. All eight final
  logs completed with the expected image and every boot succeeded on attempt 1.
  `matrix-job.log`, `matrix-attempts.txt`, `matrix-inputs.txt`,
  `matrix-validation.txt`, and `matrix-logs.tar.gz` preserve the result.

## Reproduction

```sh
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
python3 docs/evidence/smp-locking/netlink-nofcs-20261231/compare_nofcs.py \
  docs/evidence/smp-locking/netlink-nofcs-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-nofcs-20261231/before/rust.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only `SO_NOFCS` option state and its generic ABI behavior. FCS
behavior, exact receive-memory accounting, general unicast and ACK overflow,
broadcast-send-error returns, blocking waits, allocation failure/vmalloc
fallback, listener RCU/teardown, general socket families and sysfs, randomized
CRNG, and the remaining RCU/IRQ/online/SMP gates stay open.
