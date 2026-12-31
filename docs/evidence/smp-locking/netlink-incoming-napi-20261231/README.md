# Bounded AF_NETLINK `SO_INCOMING_NAPI_ID` default — 2026-12-31

Status: the pinned zero default and generic get/set routing are implemented in
the live AF_NETLINK path. Focused tests, the workspace exercise, image
verification, the complete live differential, and the pinned-QEMU matrix pass.
This is a bounded default and ABI claim only; runtime NAPI assignment, other
socket families, and SMP parity remain open. Active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:94` defines `SO_INCOMING_NAPI_ID=56`,
and the reference defconfig has `CONFIG_NET_RX_BUSY_POLL=y`. The get branch at
`net/core/sock.c:2108-2116` returns `sk_napi_id`, aggregating invalid IDs to
zero. `sock_init_data_uid` initializes that field to zero at `sock.c:3810-3813`;
the pinned netlink path has no NAPI assignment producer. Thus a new AF_NETLINK
socket returns zero. There is no set case, so the generic default at
`sock.c:2166-2170` returns `ENOPROTOOPT` after the common four-byte import at
`sock.c:1214-1220`. Generic get copy rules are at `sock.c:1733-1758,2173-2180`.

The probe confirms initial get `0` with length 4, sets of `0`, `1`, and `-1`
returning `ENOPROTOOPT`, short set returning `EINVAL`, bad set/get pointers
returning `EFAULT`, negative lengths returning `EINVAL`, short/zero/overlong
gets preserving prefix and length rules, invalid levels and unknown options
returning `ENOPROTOOPT`, and a SO_BUSY_POLL=7 control remaining unchanged. Old
Rust returned `ENOPROTOOPT` for get and for short/bad-pointer sets; `before/`
preserves the raw reference/old-image logs and intentional `DIFF-FAIL`.

## Implementation

- `rust/net/core/src/netlink.rs` adds `SO_INCOMING_NAPI_ID=56`.
- `NetlinkSockets::user_socket_option` returns zero for this producer-free
  netlink default; the set arm returns `ENOPROTOOPT` after the x86 common
  four-byte import. No NAPI state or scheduler was added.
- `rust/net/core/tests/userspace_uevent.rs` covers the zero record, signed set
  errors, invalid levels/options, and preservation of the neighboring control.
  The live probe covers short/zero/overlong gets and raw pointer ordering.

## Verification state

- Focused net-core `userspace_uevent`: **80/80 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- `cargo fmt --check` passes for `net-core` and `kernel-x86-64`. Net-core
  Clippy is clean. Target-aware x86 Clippy passes with the same 35 payload
  warnings; the complete normalized 43-diagnostic multiset is unchanged from
  the preceding `SO_DEVMEM_DONTNEED` baseline (`clippy-comparison.txt`).
- Workspace exercise exited `0`: **2,405 passed, 0 failed, 0 ignored** across
  392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input
  identity.
- Direct xtask build with the absolute record path exited `0` and produced
  image `43d2512d9f4ea9bfa4a14cfc618d0b15fb70aba705f34843ad8b3cbb88de4098`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log`
  preserve the build and successful `xtask verify`.
- The complete live differential is `DIFF-PASS` at **498 bytes per side**
  (`comparison.txt` and raw after-logs). The reference self-comparison also
  passes.
- The final matrix used QEMU **11.1.4**, q35, `cpu=qemu64`, four CPUs, and the
  immutable candidate image. It passed **20/20 DIFF-PASS**, with all eight
  final logs completed on attempt 1 and no retries. `matrix-job.log`,
  `matrix-attempts.txt`, `matrix-inputs.txt`, `matrix-validation.txt`, and
  `matrix-logs.tar.gz` preserve the result and input identity.

## Reproduction

```sh
cd rust
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
cargo test --locked -p kernel-syscall --test syscall_cells
cargo test --release --locked -p kernel-syscall --test syscall_cells
cd ..
python3 docs/evidence/smp-locking/netlink-incoming-napi-20261231/compare_napi.py \
  docs/evidence/smp-locking/netlink-incoming-napi-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-incoming-napi-20261231/rust-after.log.gz
python3 docs/evidence/smp-locking/netlink-incoming-napi-20261231/validate_matrix.py \
  /tmp/opencode/matrix-netlink-incoming-napi-20261231 \
  43d2512d9f4ea9bfa4a14cfc618d0b15fb70aba705f34843ad8b3cbb88de4098
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded direct boots use QEMU 11.1.4, q35,
`cpu=qemu64`, 2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

Runtime NAPI assignment and other socket families and options, general
socket/sysfs behavior, LSM/security hooks and SCM_SECURITY ancillary delivery,
global timestamp enablement and `SO_TIMESTAMPING`/PHC, timestamp generation and
ancillary delivery, error-queue selection/delivery including `EPOLLPRI`, filter
attachment/detachment, buffer-lock enforcement and other `sk_userlocks`
producers, priority ancillary delivery, exact `sk_rcvbuf`/truesize accounting,
TCP token allocation and dmabuf fragment processing, allocation failure/vmalloc
fallback, listener RCU/teardown, randomized CRNG, `SO_PRIORITY` credentials,
reuseport accounting and CPU selection, runtime netns busy-poll sysctl mutation
and scheduling, `SO_PREFER_BUSY_POLL` and `SO_BUSY_POLL_BUDGET` capability
rules, other-family route-cache and txhash behavior, and the remaining
RCU/IRQ/online/SMP gates stay open. Separately, negative-second
`SO_RCVTIMEO`/`SO_SNDTIMEO` logging remains blocked on a live current-task
comm/PID and rate-limit producer; no hard-coded log was substituted.
