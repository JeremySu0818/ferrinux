# Bounded AF_NETLINK `SO_DEVMEM_LINEAR`/`SO_DEVMEM_DMABUF` results — 2026-12-31

Status: the pinned unsupported-option results and common option-import ordering
are implemented in the live AF_NETLINK path. Focused tests, the workspace
exercise, image verification, the complete live differential, and the
pinned-QEMU matrix pass. This is a bounded `ENOPROTOOPT`/ABI claim only; actual
dmabuf/linear operations, other socket families, and SMP parity remain open.
Active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:138-140` defines
`SO_DEVMEM_LINEAR=78` and `SO_DEVMEM_DMABUF=79`. Neither option has a case in
the pinned generic `sk_setsockopt` or `sk_getsockopt` switches. The set path
performs the common four-byte import at `net/core/sock.c:1214-1220`, then
reaches the default `-ENOPROTOOPT` at `sock.c:1678-1680`; get reaches the
default at `sock.c:2166-2170`.

The probe tests each option independently with a SO_BUSY_POLL=7 control. Valid
set/get returns `ENOPROTOOPT`; a three-byte set returns `EINVAL`; a bad pointer
with length four returns `EFAULT`; negative length returns `EINVAL`; invalid
levels and unknown options return `ENOPROTOOPT`; the control remains 7. Old
Rust returned `ENOPROTOOPT` for short sets and bad pointers instead of
`EINVAL`/`EFAULT`; `before/` preserves the raw reference/old-image logs and the
intentional `DIFF-FAIL`.

## Implementation

- `rust/net/core/src/netlink.rs` adds `SO_DEVMEM_LINEAR=78` and
  `SO_DEVMEM_DMABUF=79`.
- The x86 generic set adapter includes both options in the common four-byte
  import path.
- `NetlinkSockets::user_set_socket_option` returns `ENOPROTOOPT` after that
  import. Get remains the generic default. No dmabuf or linear state was
  invented.
- `rust/net/core/tests/userspace_uevent.rs` covers both options, signed values,
  invalid levels/options, and preservation of the neighboring control. The live
  probe covers short sets and raw pointer faults.

## Verification state

- Focused net-core `userspace_uevent`: **81/81 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- `cargo fmt --check` passes for `net-core` and `kernel-x86-64`. Net-core
  Clippy is clean. Target-aware x86 Clippy passes with the same 35 payload
  warnings; the complete normalized 43-diagnostic multiset is unchanged from
  the preceding `SO_INCOMING_NAPI_ID` baseline (`clippy-comparison.txt`).
- Workspace exercise exited `0`: **2,406 passed, 0 failed, 0 ignored** across
  392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input
  identity.
- Direct xtask build with the absolute record path exited `0` and produced
  image `7aacb8bc9397964d3c5484c9ad502af517d83ff409601e04003b8bee34719250`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log`
  preserve the build and successful `xtask verify`.
- The complete live differential is `DIFF-PASS` at **363 bytes per side**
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
python3 docs/evidence/smp-locking/netlink-devmem-unsupported-20261231/compare_devmem_unsupported.py \
  docs/evidence/smp-locking/netlink-devmem-unsupported-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-devmem-unsupported-20261231/rust-after.log.gz
python3 docs/evidence/smp-locking/netlink-devmem-unsupported-20261231/validate_matrix.py \
  /tmp/opencode/matrix-netlink-devmem-unsupported-20261231 \
  7aacb8bc9397964d3c5484c9ad502af517d83ff409601e04003b8bee34719250
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded direct boots use QEMU 11.1.4, q35,
`cpu=qemu64`, 2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

Actual dmabuf/linear operations, other socket families and options, general
socket/sysfs behavior, LSM/security hooks and SCM_SECURITY ancillary delivery,
global timestamp enablement and `SO_TIMESTAMPING`/PHC, timestamp generation and
ancillary delivery, error-queue selection/delivery including `EPOLLPRI`, filter
attachment/detachment, buffer-lock enforcement and other `sk_userlocks`
producers, priority ancillary delivery, exact `sk_rcvbuf`/truesize accounting,
TCP token allocation and dmabuf fragment processing, allocation failure/vmalloc
fallback, listener RCU/teardown, randomized CRNG, `SO_PRIORITY` credentials,
reuseport accounting and CPU selection, runtime NAPI assignment and netns
busy-poll sysctl mutation/scheduling, `SO_PREFER_BUSY_POLL` and
`SO_BUSY_POLL_BUDGET` capability rules, other-family route-cache and txhash
behavior, and the remaining RCU/IRQ/online/SMP gates stay open. Separately,
negative-second `SO_RCVTIMEO`/`SO_SNDTIMEO` logging remains blocked on real
current-task comm/exec and PID producers plus persistent rate-limit state;
see `docs/evidence/smp-locking/timeout-producer-20261231/`.
