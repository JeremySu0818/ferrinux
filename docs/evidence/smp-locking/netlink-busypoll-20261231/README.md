# Bounded AF_NETLINK `SO_BUSY_POLL` option — 2026-12-31

Status: the pinned per-socket `sk_ll_usec` value and generic get/set routing are
implemented in the live AF_NETLINK path. Focused tests, the full workspace
exercise, image verification, the complete live differential, and the
pinned-QEMU matrix pass. This is a bounded option-state and ABI claim only;
runtime netns sysctl mutation, actual busy-poll scheduling, other socket
families, and SMP parity remain open. Active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:74` defines `SO_BUSY_POLL=46`, and the
reference defconfig has `CONFIG_NET_RX_BUSY_POLL=y`. The set branch at
`net/core/sock.c:1235-1240` rejects negative values with `EINVAL` and otherwise
stores `sk_ll_usec` without a capability check. The get branch at
`sock.c:2070-2073` returns that field through the generic four-byte record.
The initializer at `sock.c:3810-3813` reads `sysctl_net_busy_read`; the probe
observed its initial zero value.

The probe uses a new AF_NETLINK/`NETLINK_KOBJECT_UEVENT` socket. The reference
confirmed default get `0`, successful sets of `0`, `1`, `7`, and `INT_MAX`, and
negative/short-set rejection without changing the stored maximum. It also
covered short/zero/overlong gets, bad pointers, negative lengths, invalid
levels, unknown options, and close. Old Rust returned `-ENOPROTOOPT` for the
new option paths; `before/` preserves the raw reference/old-image logs and the
intentional `DIFF-FAIL`.

## Implementation

- `rust/net/core/src/netlink.rs` adds `SO_BUSY_POLL=46` and the per-socket
  unsigned `busy_poll` field (`sk_ll_usec`), initialized to zero.
- `NetlinkSockets::user_socket_option` returns that value; the set arm rejects
  negative input with `EINVAL` before committing the new value. The x86 generic
  set adapter includes the option in the common four-byte import path.
- The existing generic get adapter supplies the four-byte record and
  prefix-copy behavior. No busy-poll scheduler or runtime sysctl producer was
  added.
- `rust/net/core/tests/userspace_uevent.rs` covers signed boundaries,
  per-socket independence, byte representation, and invalid levels/options.
  The live probe covers short/zero/overlong records and raw pointer faults.

## Verification state

- Focused net-core `userspace_uevent`: **77/77 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- `cargo fmt --check` passes for `net-core` and `kernel-x86-64`. Net-core
  Clippy is clean. Target-aware x86 Clippy passes with the same 35 payload
  warnings; the complete normalized 43-diagnostic multiset is unchanged from
  the preceding `SO_PASSSEC` baseline (`clippy-comparison.txt`).
- Workspace exercise exited `0`: **2,402 passed, 0 failed, 0 ignored** across
  392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input
  identity.
- The first direct build attempt generated an image but failed while writing a
  relative `--record` path; its log is retained as
  `build-failed-relative-record.log` and is not passing evidence. The final
  direct xtask invocation used the absolute record path, exited `0`, and
  produced image `3299b40abb9716113363c50fb2ab399f605ca001b44f0393b86d410ec25c8e93`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log`
  preserve the successful build and `xtask verify`.
- The complete live differential is `DIFF-PASS` at **840 bytes per side**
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
python3 docs/evidence/smp-locking/netlink-busypoll-20261231/compare_busy_poll.py \
  docs/evidence/smp-locking/netlink-busypoll-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-busypoll-20261231/rust-after.log.gz
python3 docs/evidence/smp-locking/netlink-busypoll-20261231/validate_matrix.py \
  /tmp/opencode/matrix-netlink-busypoll-20261231 \
  3299b40abb9716113363c50fb2ab399f605ca001b44f0393b86d410ec25c8e93
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded direct boots use QEMU 11.1.4, q35,
`cpu=qemu64`, 2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

Runtime netns `sysctl_net_busy_read` mutation, actual busy-poll scheduling,
`SO_PREFER_BUSY_POLL` and `SO_BUSY_POLL_BUDGET` capability rules, other socket
families and general socket/sysfs behavior remain open. LSM/security hooks and
SCM_SECURITY ancillary delivery, global timestamp enablement and
`SO_TIMESTAMPING`/PHC, timestamp generation and ancillary delivery, error-queue
selection/delivery including `EPOLLPRI`, filter attachment/detachment,
buffer-lock enforcement and other `sk_userlocks` producers, priority ancillary
delivery, exact `sk_rcvbuf`/truesize accounting, allocation failure/vmalloc
fallback, listener RCU/teardown, randomized CRNG, `SO_PRIORITY` credentials,
reuseport accounting and CPU selection, and the remaining RCU/IRQ/online/SMP
gates stay open. Separately, negative-second `SO_RCVTIMEO`/`SO_SNDTIMEO`
logging remains blocked on a live current-task comm/PID and rate-limit
producer; no hard-coded log was substituted.
