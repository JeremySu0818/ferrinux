# Socket `SO_BUF_LOCK` bounded mask state — 2026-12-31

Status: the two-bit `sk_userlocks` mask update and generic set/get routing are
implemented in the live AF_NETLINK socket path. Focused tests and lint checks
pass, and the workspace gate passed 2,393 tests. Candidate image `f5ff05fa…`
passes `xtask verify`, and the complete live differential is `DIFF-PASS` at 980
bytes per side. Matrix job `8e66facea7db` passed 20/20 with no retries. This is
a mask-state and ABI claim only. Buffer-lock effects on actual buffer
moderation/enforcement, general
socket behavior, and SMP parity remain open; active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:127` defines `SO_BUF_LOCK` as option
72. `include/uapi/linux/socket.h:29-32` defines `SOCK_SNDBUF_LOCK=1`,
`SOCK_RCVBUF_LOCK=2`, and `SOCK_BUF_LOCK_MASK=3`. The set branch at
`net/core/sock.c:1652-1659` rejects any value with bits outside that mask and
replaces only the masked bits in `sk->sk_userlocks`; the get branch at
`sock.c:2150-2152` returns the masked value. The common four-byte import and
generic get length/fault rules are at `sock.c:1196-1220` and `sock.c:2173-2180`.
`SO_SNDBUF` sets `SOCK_SNDBUF_LOCK` at `sock.c:1338-1354`.

The baseline probe checks the default, values 1, 2, 3, 0, 4, and -1, invalid
value preservation, `SO_SNDBUF` interaction, a three-byte set, bad set/get
pointers, a two-byte get, and a negative length. The reference returns the
predicted mask transitions and errors. The old Rust image returns
`-ENOPROTOOPT` for option 72. `counterexample.md` and `before/` preserve the
derivation, probe, image, and raw logs.

## Implementation

- The existing `UserNetlinkSocket::userlocks` bitmask is initialized to zero.
- `user_set_socket_option` validates the two-bit mask, preserves other lock
  bits, and replaces only `SOCK_BUF_LOCK_MASK` bits.
- `user_socket_option` returns the masked value through the existing generic
  get path, including its prefix-copy and `optlen` write-back rules.
- The x86 generic set adapter accepts option 72 with the same four-byte import,
  short-length, and fault behavior as the other generic options.
- A focused regression covers mask transitions, invalid-bit rejection and state
  preservation, the four-byte result, `SO_SNDBUF` interaction, and invalid
  level/option handling. The live probe covers short set/get, bad pointers, and
  negative lengths.

## Verification state

- Focused net-core `userspace_uevent`: **68/68 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; logs are preserved beside this file. The target warning signatures
  match the preceding SO_RCVPRIORITY baseline.
- The preserved pre-change comparison is intentionally `DIFF-FAIL` under
  `before/`; a reference self-comparison is `DIFF-PASS` at 980 bytes per side.
- Workspace job `a581ed44b2c2` exited `0`: **2,393 passed, 0 failed, 0 ignored**
  across 392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input identity.
- Build job `74e0b2049471` exited `0` and produced image
  `f5ff05fad41c9b37b93dbc637cf88d1f9457abdd86850e317a9c675c7daf0d20`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log` preserve
  the build and successful image verification. The complete live differential is
  `DIFF-PASS` at 980 bytes per side (`comparison.txt` and raw after-logs).
- Matrix job `8e66facea7db` exited `0`: **20/20 DIFF-PASS**, with all eight
  final logs completed on attempt 1 and no retries. Every raw log and metadata
  record identifies the verified image. `matrix-job.log`, `matrix-job.json`,
  `matrix-attempts.txt`, `matrix-inputs.txt`, `matrix-validation.txt`, and
  `matrix-logs.tar.gz` preserve the result and input identity.

## Reproduction

```sh
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
python3 docs/evidence/smp-locking/netlink-buflock-20261231/compare_buflock.py \
  docs/evidence/smp-locking/netlink-buflock-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-buflock-20261231/before/rust.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only `SO_BUF_LOCK` mask state and its generic ABI behavior.
The effects of `SOCK_SNDBUF_LOCK` and `SOCK_RCVBUF_LOCK` on actual buffer
moderation and enforcement, including `sk_stream_moderate_sndbuf`, remain open,
along with other `sk_userlocks` producers and protocol-specific lock bits, as do
exact receive-memory accounting, general unicast and ACK overflow,
broadcast-send-error returns, blocking waits, allocation failure/vmalloc
fallback, listener RCU/teardown, general socket families and sysfs, randomized
CRNG, SO_PRIORITY credentials, priority ancillary delivery, and the remaining
RCU/IRQ/online/SMP gates.
