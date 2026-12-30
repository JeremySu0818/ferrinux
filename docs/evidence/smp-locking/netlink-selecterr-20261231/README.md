# Socket `SO_SELECT_ERR_QUEUE` bounded flag state — 2026-12-31

Status: the per-socket `SOCK_SELECT_ERR_QUEUE` flag and generic set/get routing
are implemented in the live AF_NETLINK socket path. Focused tests and lint
checks pass, and workspace job `b84a22c6e999` passed 2,395 tests. Candidate
image `464faadbc259…` passes `xtask verify`, and the complete live differential
is `DIFF-PASS` at 619 bytes per side. Matrix job `51c2c3136872` passed 20/20
with no retries. This is a flag-state and generic ABI claim only. Error-queue
selection, delivery, and the resulting `EPOLLPRI` behavior remain open;
general socket behavior and SMP parity also remain open; active `smp` remains
`recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:72` defines `SO_SELECT_ERR_QUEUE` as
option 45, and `include/net/sock.h:1017` defines the corresponding socket flag.
The set branch at `net/core/sock.c:1557-1559` stores `SOCK_SELECT_ERR_QUEUE`
with the common `valbool` normalization; the get branch at `sock.c:2066-2068`
reads the same flag. The common four-byte import and generic get length/fault
rules are at `sock.c:1196-1220` and `sock.c:2173-2180`.

The baseline probe checks the default, sets 1, 2, 0, and -1, a three-byte set,
bad set/get pointers, a two-byte get, and a negative length. The reference
returns the predicted flag transitions and generic errors. The old Rust image
returns `-ENOPROTOOPT` for option 45. `counterexample.md` and `before/` preserve
the derivation, probe, image, and raw logs; the preserved pre-change comparison
is intentionally `DIFF-FAIL`, while the reference self-comparison passes.

The pinned consumer at `net/core/datagram.c:950-954` uses this flag to add
`EPOLLPRI` when an error or error queue is present. That polling/error-queue
path is not implemented by this unit and remains an explicit gate.

## Implementation

- `UserNetlinkSocket` carries `select_err_queue`, initialized false.
- `user_set_socket_option` applies the pinned `valbool` transition.
- `user_socket_option` returns the flag through the existing generic get path,
  including its prefix-copy and `optlen` write-back rules.
- The x86 generic set adapter accepts option 45 with the same four-byte import,
  short-length, and fault behavior as the other generic options.
- A focused regression covers the default, nonzero/negative `valbool`
  normalization, the four-byte result, per-socket independence, and invalid
  level/option handling. The live probe covers short set/get, bad pointers, and
  negative lengths.

## Verification state

- Focused net-core `userspace_uevent`: **70/70 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; logs are preserved beside this file. The target diagnostic multiset
  matches the preceding SO_LOCK_FILTER baseline, with no new error.
- Workspace job `b84a22c6e999` exited `0`: **2,395 passed, 0 failed, 0 ignored**
  across 392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input identity.
- Build job `46f440117a97` exited `0` and produced image
  `464faadbc2591eea0c822289344944f5e497863fdb9fbe44cdfaf81f26128e51`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log` preserve
  the build and successful image verification.
- The complete live differential is `DIFF-PASS` at 619 bytes per side
  (`comparison.txt` and raw after-logs), including the `valbool` transitions,
  short set/get, pointer faults, and negative length. The reference
  self-comparison also passes.
- Matrix job `51c2c3136872` exited `0`: **20/20 DIFF-PASS**, with all eight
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
python3 docs/evidence/smp-locking/netlink-selecterr-20261231/compare_selecterr.py \
  docs/evidence/smp-locking/netlink-selecterr-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-selecterr-20261231/rust-after.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only `SO_SELECT_ERR_QUEUE` flag state and its generic ABI
behavior. Error-queue selection and delivery, including `EPOLLPRI`, remain open,
as do filter attachment/detachment, buffer-lock enforcement and other
`sk_userlocks` producers, priority ancillary delivery, exact receive-memory
accounting, general socket families and sysfs, allocation failure/vmalloc
fallback, listener RCU/teardown, randomized CRNG, SO_PRIORITY credentials, and
the remaining RCU/IRQ/online/SMP gates.
