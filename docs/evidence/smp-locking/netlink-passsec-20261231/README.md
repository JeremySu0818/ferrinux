# Bounded AF_NETLINK `SO_PASSSEC` option — 2026-12-31

Status: the pinned per-socket `sk_scm_security` boolean and generic get/set
routing are implemented in the live AF_NETLINK path. Focused tests, the full
workspace exercise, image verification, the complete live differential, and
the pinned-QEMU matrix pass. This is a boolean-state and ABI claim only; LSM,
SCM_SECURITY ancillary delivery, other socket families, and SMP parity remain
open. Active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:54` defines `SO_PASSSEC=34`, and the
reference defconfig has `CONFIG_SECURITY_NETWORK=y`. The set branch at
`net/core/sock.c:1568-1573` stores `valbool` when `sk_may_scm_recv(sk)` is
true; the get branch at `sock.c:2007-2012` returns that flag. The helper at
`include/net/sock.h:3009-3013` explicitly includes AF_NETLINK, so this bounded
path does not assume credentials or capabilities. Common set import and get
copy rules are at `sock.c:1196-1220` and `1733-1758,2173-2180`.

The probe uses a new AF_NETLINK/`NETLINK_KOBJECT_UEVENT` socket. The reference
confirmed default get `0`, successful sets of `0`, `1`, `2`, and `-1` producing
get values `0`, `1`, `1`, and `1`, plus short/zero/overlong gets, bad pointers,
negative lengths, invalid levels, unknown options, and close. Old Rust returned
`-ENOPROTOOPT` for the new option paths; `before/` preserves the raw
reference/old-image logs and intentional `DIFF-FAIL`.

## Implementation

- `rust/net/core/src/netlink.rs` adds `SO_PASSSEC=34` and the per-socket
  `scm_security` boolean, initialized false.
- `NetlinkSockets::user_socket_option` returns that flag; the set arm stores
  `value != 0` with the pinned `valbool` normalization. The x86 generic set
  adapter includes the option in the common four-byte import path.
- The existing generic get adapter supplies the four-byte record and
  prefix-copy behavior. No LSM hook or SCM_SECURITY delivery was added.
- `rust/net/core/tests/userspace_uevent.rs` covers default state, signed
  `valbool` transitions, byte representation, and invalid levels/options. The
  live probe covers short/zero/overlong records and raw pointer faults.

## Verification state

- Focused net-core `userspace_uevent`: **76/76 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- `cargo fmt --check` passes for `net-core` and `kernel-x86-64`. Net-core
  Clippy is clean. The target-aware x86 Clippy command passes with the same
  35 payload warnings; the normalized 43-diagnostic multiset is unchanged
  from the preceding reserved-memory baseline (`clippy-comparison.txt`).
- Workspace exercise exited `0`: **2,401 passed, 0 failed, 0 ignored** across
  392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input
  identity.
- Direct xtask build exited `0` and produced image
  `a47feb46f45bb063182dbbb2373bef29a4be8f4d4a70b7327e5730ac89dc2c5e`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log`
  preserve the build and successful `xtask verify`.
- The complete live differential is `DIFF-PASS` at **704 bytes per side**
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
python3 docs/evidence/smp-locking/netlink-passsec-20261231/compare_passsec.py \
  docs/evidence/smp-locking/netlink-passsec-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-passsec-20261231/rust-after.log.gz
python3 docs/evidence/smp-locking/netlink-passsec-20261231/validate_matrix.py \
  /tmp/opencode/matrix-netlink-passsec-20261231 \
  a47feb46f45bb063182dbbb2373bef29a4be8f4d4a70b7327e5730ac89dc2c5e
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded direct boots use QEMU 11.1.4, q35,
`cpu=qemu64`, 2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

LSM/security hooks and SCM_SECURITY ancillary delivery, other socket families,
general socket/sysfs behavior, global timestamp enablement and
`SO_TIMESTAMPING`/PHC, timestamp generation and ancillary delivery,
error-queue selection/delivery including `EPOLLPRI`, filter
attachment/detachment, buffer-lock enforcement and other `sk_userlocks`
producers, priority ancillary delivery, exact `sk_rcvbuf`/truesize accounting,
allocation failure/vmalloc fallback, listener RCU/teardown, randomized CRNG,
`SO_PRIORITY` credentials, reuseport accounting and CPU selection, and the
remaining RCU/IRQ/online/SMP gates stay open. Separately, negative-second
`SO_RCVTIMEO`/`SO_SNDTIMEO` logging remains blocked on a live current-task
comm/PID and rate-limit producer; no hard-coded log was substituted.
