# Socket `SO_PEERNAME` bounded peer-address state — 2026-12-31

Status: the peer-address result and its dedicated getsockopt routing are
implemented in the live AF_NETLINK socket path. Focused tests and lint checks
pass, and workspace job `1f6116e446a0` passed 2,398 tests. Candidate image
`954f61fede7f…` passes `xtask verify`, and the complete live differential is
`DIFF-PASS` at 648 bytes per side. Matrix job `56042293decb` passed 20/20
with no retries. This is a peer-state and generic ABI claim only.
LSM/security hooks, other socket families, general socket behavior, and SMP
parity remain open; active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:49` defines `SO_PEERNAME` as option
28. The branch at `net/core/sock.c:1986-1997` calls `sock->ops->getname(..., 2)`,
maps a negative result to ENOTCONN, rejects `lv < len` with EINVAL, copies exactly
`len` bytes, and writes the resulting length through `lenout`. The netlink
implementation at `net/netlink/af_netlink.c:1131-1152` returns a 12-byte
`sockaddr_nl`; any nonzero `peer` selects `dst_portid` and the group mask derived
from `dst_group`, while zero selects the bound local address. New destinations
are zero, and `netlink_connect` publishes the saved destination. The common
optlen import and negative-length rule are at `sock.c:1733-1756`.

The baseline probe checks the unconnected default, four-byte and zero-length
gets, an overlong 13-byte get, a negative length, bad value/length pointers, and
a connected peer with pid 123/groups 1. The reference confirmed every predicted
record and error. The old Rust image returns `-ENOPROTOOPT` for option 28.
`counterexample.md` and `before/` preserve the derivation, probe, image, and raw
logs; the pre-change comparison is intentionally `DIFF-FAIL`, while the
reference self-comparison passes.

## Implementation

- `UserPeerName` carries the 12-byte `SockAddrNl` result and the caller's copy
  length.
- `user_peer_name_option` reuses `user_getname(fd, true)`, maps a negative
  getname result to ENOTCONN, and rejects lengths greater than 12 with EINVAL.
- The x86 `get_socket_option` branch copies only the requested prefix, skips a
  zero-byte copy, and writes `optlen` only after a successful value copy.
  Overlong and fault exits leave the input length unchanged.
- A focused regression covers the default and connected addresses, zero/short
  lengths, overlong and negative lengths, and invalid descriptors. The live
  probe covers bad value/length pointers and the complete transcript.

## Verification state

- Focused net-core `userspace_uevent`: **73/73 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; logs are preserved beside this file. The target diagnostic multiset
  matches the preceding incoming-CPU baseline, with no new error.
- Workspace job `1f6116e446a0` exited `0`: **2,398 passed, 0 failed, 0 ignored**
  across 392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input identity.
- Build job `e0aaf76f65c4` exited `0` and produced image
  `954f61fede7fa3174b4548b1e4488028f6e32aff09a8b326ff766f352228207d`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log` preserve
  the build and successful image verification.
- The complete live differential is `DIFF-PASS` at 648 bytes per side
  (`comparison.txt` and raw after-logs), including default and connected peer
  records, zero/short/overlong/negative lengths, and pointer faults. The
  reference self-comparison also passes.
- Matrix job `56042293decb` exited `0`: **20/20 DIFF-PASS**, with all eight
  final logs completed on attempt 1 and no retries. Every raw log and metadata
  record identifies the verified image. `matrix-job.log`, `matrix-job.json`,
  `matrix-attempts.txt`, `matrix-inputs.txt`, `matrix-validation.txt`, and
  `matrix-logs.tar.gz` preserve the result and input identity.

## Reproduction

```sh
cd rust
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
cd ..
python3 docs/evidence/smp-locking/netlink-peername-20261231/compare_peername.py \
  docs/evidence/smp-locking/netlink-peername-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-peername-20261231/rust-after.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only AF_NETLINK `SO_PEERNAME` peer state and its dedicated
getsockopt ABI behavior. LSM/security hooks, other socket families, general
socket behavior, global timestamp enablement, `SO_TIMESTAMPING` records and PHC
binding, timestamp generation and ancillary delivery, error-queue selection and
delivery (including `EPOLLPRI`), filter attachment/detachment, buffer-lock
enforcement and other `sk_userlocks` producers, priority ancillary delivery,
exact receive-memory accounting, allocation failure/vmalloc fallback, listener
RCU/teardown, randomized CRNG, SO_PRIORITY credentials, reuseport accounting and
CPU selection, and the remaining RCU/IRQ/online/SMP gates remain open.
