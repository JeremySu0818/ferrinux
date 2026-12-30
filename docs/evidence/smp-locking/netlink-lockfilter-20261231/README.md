# Socket `SO_LOCK_FILTER` bounded flag state — 2026-12-31

Status: the per-socket `SOCK_FILTER_LOCKED` flag and generic set/get routing are
implemented in the live AF_NETLINK socket path. Focused tests and lint checks
pass, and the workspace gate passed 2,394 tests. Candidate image `d6105e25…`
passes `xtask verify`, and the complete live differential is `DIFF-PASS` at 666
bytes per side. Matrix job `0173c4e45e68` passed 20/20 with no retries. This is
a flag-state and ABI claim only. Filter attachment, detachment, and their
locking effects remain open;
general socket behavior and SMP parity also remain open; active `smp` remains
`recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:70` defines `SO_LOCK_FILTER` as option
44. The set branch at `net/core/sock.c:1521-1526` returns `-EPERM` when
`SOCK_FILTER_LOCKED` is already set and the requested `valbool` is zero;
otherwise it stores `valbool`. The get branch at `sock.c:2058-2060` reads the
same flag. The common four-byte import and generic get length/fault rules are at
`sock.c:1196-1220` and `sock.c:2173-2180`.

The baseline probe checks the default, set 0, set 1, rejected clear, nonzero
valbool, rejected clear again, a three-byte set, bad set/get pointers, a
two-byte get, and a negative length. The reference returns the predicted flag
transitions and `-EPERM` for the locked clear. The old Rust image returns
`-ENOPROTOOPT` for option 44. `counterexample.md` and `before/` preserve the
derivation, probe, image, and raw logs.

## Implementation

- `UserNetlinkSocket` carries `filter_locked`, initialized false.
- `user_set_socket_option` rejects clearing an already locked flag with
  `EPERM` and otherwise applies the pinned `valbool` transition.
- `user_socket_option` returns the flag through the existing generic get path,
  including its prefix-copy and `optlen` write-back rules.
- The x86 generic set adapter accepts option 44 with the same four-byte import,
  short-length, and fault behavior as the other generic options.
- A focused regression covers idempotent set, rejected clear with state
  preservation, nonzero valbool, the four-byte result, per-socket independence,
  and invalid level/option handling. The live probe covers short set/get, bad
  pointers, and negative lengths.

## Verification state

- Focused net-core `userspace_uevent`: **69/69 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; logs are preserved beside this file. The target warning signatures
  match the preceding SO_BUF_LOCK baseline.
- The preserved pre-change comparison is intentionally `DIFF-FAIL` under
  `before/`; a reference self-comparison is `DIFF-PASS` at 666 bytes per side.
- Workspace job `ea9d47043646` exited `0`: **2,394 passed, 0 failed, 0 ignored**
  across 392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input identity.
- Build job `1c285ddec4a3` exited `0` and produced image
  `d6105e25964ede970b1c90590f6dee62dfc0169caf7d715fdce6dc628b0e85d2`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log` preserve
  the build and successful image verification. The complete live differential is
  `DIFF-PASS` at 666 bytes per side (`comparison.txt` and raw after-logs).
- Matrix job `0173c4e45e68` exited `0`: **20/20 DIFF-PASS**, with all eight
  final logs completed on attempt 1 and no retries. Every raw log and metadata
  record identifies the verified image. `matrix-job.log`, `matrix-job.json`,
  `matrix-attempts.txt`, `matrix-inputs.txt`, `matrix-validation.txt`, and
  `matrix-logs.tar.gz` preserve the result and input identity.

## Reproduction

```sh
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
python3 docs/evidence/smp-locking/netlink-lockfilter-20261231/compare_lockfilter.py \
  docs/evidence/smp-locking/netlink-lockfilter-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-lockfilter-20261231/before/rust.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only `SO_LOCK_FILTER` flag state and its generic ABI behavior.
Filter attachment, detachment, and their locking effects remain open, as do
exact receive-memory accounting, general unicast and ACK overflow,
broadcast-send-error returns, blocking waits, allocation failure/vmalloc
fallback, listener RCU/teardown, general socket families and sysfs, randomized
CRNG, SO_PRIORITY credentials, priority ancillary delivery, buffer-lock
enforcement and other `sk_userlocks` producers, and the remaining
RCU/IRQ/online/SMP gates.
