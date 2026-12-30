# Socket `SO_INCOMING_CPU` bounded signed state — 2026-12-31

Status: the per-socket signed `sk_incoming_cpu` field and generic set/get routing
are implemented in the live AF_NETLINK socket path. Focused tests and lint
checks pass, and workspace job `f2a57df3f18e` passed 2,397 tests. Candidate
image `8d1c201e3997…` passes `xtask verify`, and the complete live differential
is `DIFF-PASS` at 658 bytes per side. Matrix job `f6aee4098b02` passed 20/20
with no retries. This is a direct per-socket state and generic ABI
claim only. Reuseport accounting and CPU selection/scheduling for families with
a reuseport callback remain open; general socket behavior and SMP parity also
remain open; active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:80` defines `SO_INCOMING_CPU` as option
49. The set branch at `net/core/sock.c:1589-1591` calls
`reuseport_update_incoming_cpu`; the no-callback branch at
`net/core/sock_reuseport.c:65-76` writes the signed `int` directly and returns.
The pinned netlink path does not assign `sk_reuseport_cb`, and socket allocation
is zeroed, so this is the live branch. The get branch at `sock.c:2091-2093`
reads the same field, and `sock.c:3818` initializes it to -1. The common
four-byte import and generic get length/fault rules are at `sock.c:1196-1220`
and `sock.c:2173-2180`.

The baseline probe checks the default, signed values 0, 3, -1, `INT_MAX`,
`INT_MIN`, and 1, a three-byte set, bad set/get pointers, a two-byte get, and a
negative length. The reference confirmed every predicted value. The old Rust
image returns `-ENOPROTOOPT` for option 49. `counterexample.md` and `before/`
preserve the derivation, probe, image, and raw logs; the pre-change comparison
is intentionally `DIFF-FAIL`, while the reference self-comparison passes.

## Implementation

- `UserNetlinkSocket` carries `incoming_cpu: i32`, initialized to -1.
- `user_set_socket_option` stores the signed value directly for AF_NETLINK.
- `user_socket_option` returns the same signed value through the existing
  generic get path, including prefix-copy and `optlen` write-back rules.
- The x86 generic set adapter accepts option 49 with the same four-byte import,
  short-length, and fault behavior as the other generic options.
- A focused regression covers the default, all signed boundary values,
  per-socket independence, the four-byte result, and invalid level/option
  handling. The live probe covers short set/get, bad pointers, and negative
  lengths.

## Verification state

- Focused net-core `userspace_uevent`: **72/72 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; logs are preserved beside this file. The target diagnostic multiset
  matches the preceding timestamp baseline, with no new error.
- Workspace job `f2a57df3f18e` exited `0`: **2,397 passed, 0 failed, 0 ignored**
  across 392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input identity.
- Build job `46e9c0b02539` exited `0` and produced image
  `8d1c201e3997866a5622738439b00869cfbcf690037bbbc4fa648b291a504d4e`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log` preserve
  the build and successful image verification.
- The complete live differential is `DIFF-PASS` at 658 bytes per side
  (`comparison.txt` and raw after-logs), including every signed value, short
  set/get, pointer faults, and negative length. The reference self-comparison
  also passes.
- Matrix job `f6aee4098b02` exited `0`: **20/20 DIFF-PASS**, with all eight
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
python3 docs/evidence/smp-locking/netlink-incoming-cpu-20261231/compare_incoming_cpu.py \
  docs/evidence/smp-locking/netlink-incoming-cpu-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-incoming-cpu-20261231/rust-after.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only direct AF_NETLINK `SO_INCOMING_CPU` state and its generic
ABI behavior. Reuseport accounting and CPU selection/scheduling for families
with a reuseport callback remain open, as do global timestamp enablement,
`SO_TIMESTAMPING` records and PHC binding, timestamp generation and ancillary
delivery, error-queue selection and delivery (including `EPOLLPRI`), filter
attachment/detachment, buffer-lock enforcement and other `sk_userlocks`
producers, priority ancillary delivery, exact receive-memory accounting, general
socket families and sysfs, allocation failure/vmalloc fallback, listener
RCU/teardown, randomized CRNG, SO_PRIORITY credentials, and the remaining
RCU/IRQ/online/SMP gates.
