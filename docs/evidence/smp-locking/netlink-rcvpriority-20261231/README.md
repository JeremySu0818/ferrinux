# Socket `SO_RCVPRIORITY` bounded option state — 2026-12-31

Status: the per-socket boolean and generic set/get routing are implemented in
the live AF_NETLINK socket path. Focused tests and lint checks pass, and the
workspace gate passed 2,392 tests, candidate image `a9e4fa9c…` passes
`xtask verify`, and the complete live differential is `DIFF-PASS` at 548 bytes
per side. Matrix job `6273ee71f5d8` passed 20/20 with no retries. This is an
option-state claim only. Ancillary priority delivery, general socket behavior,
and SMP parity remain open; active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:146` defines `SO_RCVPRIORITY` as option
82. `net/core/sock.c:1196-1220` requires a four-byte set input and converts any
nonzero value to one. The set branch at `sock.c:1541-1543` stores
`SOCK_RCVPRIORITY` without a capability check; the get branch at `sock.c:2026-
2028` reads the same flag. The generic get path at `sock.c:1733-1758,2173-2180`
copies at most four bytes and writes the resulting length. Negative lengths fail
with `EINVAL`, short sets fail before reading the value, and short gets copy the
requested prefix.

The baseline probe creates a new AF_NETLINK socket and checks the default,
values 1, 2, 0, and -1, a three-byte set, bad set/get pointers, a two-byte get,
and a negative length. The reference returns default zero and normalizes the
values to 1, 1, 0, 1. The old Rust image returns `-ENOPROTOOPT` for these
operations. `counterexample.md` and `before/` preserve the derivation, probe,
image, and raw logs.

## Implementation

- `UserNetlinkSocket` carries `rcvpriority`, initialized false.
- `user_set_socket_option` and `user_socket_option` implement the pinned
  `valbool` state transitions through the existing generic socket-option path.
- The x86 generic set adapter accepts option 82 with the same four-byte import,
  short-length, and fault behavior as the other boolean options. Generic get
  continues to use the existing prefix-copy and `optlen` write-back rules.
- A focused regression covers default state, nonzero normalization, clearing,
  the four-byte result, and invalid level/option handling. The live probe covers
  short set/get, bad pointers, and negative lengths.

## Verification state

- Focused net-core `userspace_uevent`: **67/67 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; logs are preserved beside this file. The target warning signatures
  match the preceding RCVMARK baseline.
- The preserved pre-change comparison is intentionally `DIFF-FAIL` under
  `before/`; a reference self-comparison is `DIFF-PASS` at 548 bytes per side.
- Workspace job `d15e78036587` exited `0`: **2,392 passed, 0 failed, 0 ignored**
  across 392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input identity.
- Build job `30d8d4c1e5c8` exited `0` and produced image
  `a9e4fa9c6eae8b96374f17fc411a730372f3ae688e46e72857d17f4ab31ec631`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log` preserve
  the build and successful image verification. The complete live differential is
  `DIFF-PASS` at 548 bytes per side (`comparison.txt` and raw after-logs).
- Matrix job `6273ee71f5d8` exited `0`: **20/20 DIFF-PASS**, with all eight
  final logs completed on attempt 1 and no retries. Every raw log and metadata
  record identifies the verified image. `matrix-job.log`, `matrix-job.json`,
  `matrix-attempts.txt`, `matrix-inputs.txt`, `matrix-validation.txt`, and
  `matrix-logs.tar.gz` preserve the result and input identity.

## Reproduction

```sh
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
python3 docs/evidence/smp-locking/netlink-rcvpriority-20261231/compare_rcvpriority.py \
  docs/evidence/smp-locking/netlink-rcvpriority-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-rcvpriority-20261231/before/rust.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only `SO_RCVPRIORITY` option state and its generic ABI behavior.
The pinned `sock_recv_priority` ancillary delivery at `net/socket.c:1118-1135`
and receive dispatch at `include/net/sock.h:2911-2923`, exact receive-memory
accounting, general unicast and ACK overflow,
broadcast-send-error returns, blocking waits, allocation failure/vmalloc
fallback, listener RCU/teardown, general socket families and sysfs, randomized
CRNG, SO_PRIORITY credentials, and the remaining RCU/IRQ/online/SMP gates stay
open.
