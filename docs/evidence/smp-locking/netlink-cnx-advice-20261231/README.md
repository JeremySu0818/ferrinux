# Bounded AF_NETLINK `SO_CNX_ADVICE` option — 2026-12-31

Status: the pinned AF_NETLINK set behavior is implemented through the live
x86 socket-option path. For this family the value-1 `dst_negative_advice`
call is a no-op because the socket has no txhash or destination-cache
producer. Focused tests, the workspace exercise, image verification, the
complete live differential, and the pinned-QEMU matrix pass. This is a bounded
no-op and ABI claim only; route-cache behavior for other families, general
socket/sysfs behavior, and SMP parity remain open. Active `smp` remains
`recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:88` defines `SO_CNX_ADVICE=53`.
The set branch at `net/core/sock.c:1593-1596` calls `dst_negative_advice`
only for value 1; all other values have no branch effect. The common
four-byte import is at `sock.c:1214-1220`.

`sk_alloc` uses `__GFP_ZERO` at `sock.c:2306-2312`, so a new socket starts
with zero txhash and a NULL destination cache. `sk_rethink_txhash` at
`include/net/sock.h:2187-2194` requires a nonzero txhash and enabled rehash;
`__dst_negative_advice` at `sock.h:2216-2225` requires a destination with a
negative-advice operation. The pinned netlink path has no `sk_set_txhash`,
`sk_setup_caps`, or `sk_dst_set` caller, so the value-1 call is a no-op for
this family. There is no SO_CNX_ADVICE get case and get remains ENOPROTOOPT.

The probe sets SO_BUSY_POLL=7 as a neighboring control, then tries values 0,
1, 2, -1, INT_MAX, and INT_MIN. The reference returns 0 for every set and
preserves the control value 7. It also covers short set, bad value pointer,
negative length, invalid levels, unknown options, and close. Old Rust returned
-ENOPROTOOPT for the new sets; `before/` preserves the raw reference/old-image
logs and intentional DIFF-FAIL.

## Implementation

- `rust/net/core/src/netlink.rs` adds `SO_CNX_ADVICE=53`.
- The x86 generic set adapter includes the option in the common four-byte
  import path.
- `NetlinkSockets::user_set_socket_option` has a commented no-op arm for
  AF_NETLINK. No txhash, route-cache, or other-family state was invented.
- `rust/net/core/tests/userspace_uevent.rs` covers every signed set category,
  the get error, invalid levels/options, and preservation of the neighboring
  busy-poll value. The live probe covers pointer and length ordering.

## Verification state

- Focused net-core `userspace_uevent`: **78/78 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- `cargo fmt --check` passes for `net-core` and `kernel-x86-64`. Net-core
  Clippy is clean. Target-aware x86 Clippy passes with the same 35 payload
  warnings; the complete normalized 43-diagnostic multiset is unchanged from
  the preceding `SO_BUSY_POLL` baseline (`clippy-comparison.txt`).
- Workspace exercise exited `0`: **2,403 passed, 0 failed, 0 ignored** across
  392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input
  identity.
- Direct xtask build with the absolute record path exited `0` and produced
  image `ed3bd4be3599901dec47bae8d478f3cc206417907a352504b679a6067780ac0b`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log`
  preserve the build and successful `xtask verify`.
- The complete live differential is `DIFF-PASS` at **343 bytes per side**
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
python3 docs/evidence/smp-locking/netlink-cnx-advice-20261231/compare_cnx_advice.py \
  docs/evidence/smp-locking/netlink-cnx-advice-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-cnx-advice-20261231/rust-after.log.gz
python3 docs/evidence/smp-locking/netlink-cnx-advice-20261231/validate_matrix.py \
  /tmp/opencode/matrix-netlink-cnx-advice-20261231 \
  ed3bd4be3599901dec47bae8d478f3cc206417907a352504b679a6067780ac0b
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded direct boots use QEMU 11.1.4, q35,
`cpu=qemu64`, 2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

Route-cache and txhash behavior for other families, general socket families
and options, general socket/sysfs behavior, LSM/security hooks and
SCM_SECURITY ancillary delivery, global timestamp enablement and
`SO_TIMESTAMPING`/PHC, timestamp generation and ancillary delivery, error-queue
selection/delivery including `EPOLLPRI`, filter attachment/detachment,
buffer-lock enforcement and other `sk_userlocks` producers, priority ancillary
delivery, exact `sk_rcvbuf`/truesize accounting, allocation failure/vmalloc
fallback, listener RCU/teardown, randomized CRNG, `SO_PRIORITY` credentials,
reuseport accounting and CPU selection, runtime netns busy-poll sysctl
mutation and scheduling, `SO_PREFER_BUSY_POLL` and `SO_BUSY_POLL_BUDGET`
capability rules, and the remaining RCU/IRQ/online/SMP gates stay open.
Separately, negative-second `SO_RCVTIMEO`/`SO_SNDTIMEO` logging remains
blocked on a live current-task comm/PID and rate-limit producer; no hard-coded
log was substituted.
