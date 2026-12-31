# Bounded AF_NETLINK `SO_DEVMEM_DONTNEED` result — 2026-12-31

Status: the pinned non-TCP error and common option-import ordering are
implemented in the live AF_NETLINK path. Focused tests, the workspace
exercise, image verification, the complete live differential, and the
pinned-QEMU matrix pass. This is a bounded `EBADF`/ABI claim only; TCP token
allocation, dmabuf fragment processing, other socket families, and SMP parity
remain open. Active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:142` defines `SO_DEVMEM_DONTNEED=80`,
and the reference defconfig has `CONFIG_PAGE_POOL=y`. The set branch at
`net/core/sock.c:1299-1302` calls `sock_devmem_dontneed` after the common
four-byte import at `sock.c:1214-1220`. For AF_NETLINK, `sk_is_tcp` is false,
so the helper returns `EBADF` at `sock.c:1095-1096` before token-length
validation, allocation, or fragment processing at `sock.c:1098-1142`.
There is no get case, so get remains `ENOPROTOOPT` through the generic default.

The probe uses a new AF_NETLINK socket and a SO_BUSY_POLL=7 control. Declared
lengths 4, 5, 8, and 4096 return `EBADF`, including 4096 with only a four-byte
valid buffer because the non-TCP guard precedes token validation. Lengths 3
and 0 return `EINVAL` before pointer access; a bad pointer with length 4
returns `EFAULT`, while the same bad pointer with length 3 returns `EINVAL`.
Negative length returns `EINVAL`, invalid levels and unknown options return
`ENOPROTOOPT`, and the control remains 7. Old Rust returned `ENOPROTOOPT` for
the new sets; `before/` preserves the raw reference/old-image logs and the
intentional `DIFF-FAIL`.

## Implementation

- `rust/net/core/src/netlink.rs` adds `SO_DEVMEM_DONTNEED=80`.
- The x86 generic set adapter includes the option in the common four-byte
  import path, preserving short-length and pointer-fault precedence.
- `NetlinkSockets::user_set_socket_option` returns `EBADF` for this non-TCP
  family before any token validation or allocation. No dmabuf or fragment
  state was invented.
- `rust/net/core/tests/userspace_uevent.rs` covers the non-TCP result, get
  error, invalid levels/options, and preservation of the neighboring control.
  The live probe covers malformed and oversized declared lengths and raw
  pointer ordering.

## Verification state

- Focused net-core `userspace_uevent`: **79/79 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- `cargo fmt --check` passes for `net-core` and `kernel-x86-64`. Net-core
  Clippy is clean. Target-aware x86 Clippy passes with the same 35 payload
  warnings; the complete normalized 43-diagnostic multiset is unchanged from
  the preceding `SO_CNX_ADVICE` baseline (`clippy-comparison.txt`).
- Workspace exercise exited `0`: **2,404 passed, 0 failed, 0 ignored** across
  392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input
  identity.
- Direct xtask build with the absolute record path exited `0` and produced
  image `5fb467368cf8f1a7d0e768f7bce0c7b7ffa01ba7d4de5f4b9db26ed1ef930e44`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log`
  preserve the build and successful `xtask verify`.
- The complete live differential is `DIFF-PASS` at **285 bytes per side**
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
python3 docs/evidence/smp-locking/netlink-devmem-dontneed-20261231/compare_devmem.py \
  docs/evidence/smp-locking/netlink-devmem-dontneed-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-devmem-dontneed-20261231/rust-after.log.gz
python3 docs/evidence/smp-locking/netlink-devmem-dontneed-20261231/validate_matrix.py \
  /tmp/opencode/matrix-netlink-devmem-dontneed-20261231 \
  5fb467368cf8f1a7d0e768f7bce0c7b7ffa01ba7d4de5f4b9db26ed1ef930e44
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded direct boots use QEMU 11.1.4, q35,
`cpu=qemu64`, 2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

TCP token allocation, dmabuf fragment processing, other socket families and
options, general socket/sysfs behavior, LSM/security hooks and SCM_SECURITY
ancillary delivery, global timestamp enablement and `SO_TIMESTAMPING`/PHC,
timestamp generation and ancillary delivery, error-queue selection/delivery
including `EPOLLPRI`, filter attachment/detachment, buffer-lock enforcement
and other `sk_userlocks` producers, priority ancillary delivery, exact
`sk_rcvbuf`/truesize accounting, allocation failure/vmalloc fallback, listener
RCU/teardown, randomized CRNG, `SO_PRIORITY` credentials, reuseport accounting
and CPU selection, runtime netns busy-poll sysctl mutation and scheduling,
`SO_PREFER_BUSY_POLL` and `SO_BUSY_POLL_BUDGET` capability rules, other-family
route-cache and txhash behavior, and the remaining RCU/IRQ/online/SMP gates
stay open. Separately, negative-second `SO_RCVTIMEO`/`SO_SNDTIMEO` logging
remains blocked on a live current-task comm/PID and rate-limit producer; no
hard-coded log was substituted.
