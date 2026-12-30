# Bounded AF_NETLINK `SO_RESERVE_MEM` option — 2026-12-31

Status: the pinned unsupported-family get/set results and generic socket-option
ABI routing are implemented in the live AF_NETLINK path. Focused tests, the
full workspace exercise, image verification, the complete live differential,
and the pinned-QEMU matrix pass. This is not reserved-memory accounting, memcg
charging, TCP support, general socket behavior, or SMP parity. Active `smp`
remains `recheck` and unrelated gates remain open.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:129` defines `SO_RESERVE_MEM=73`;
`include/linux/sizes.h:51` defines `SZ_1G` as `0x40000000`. The set branch at
`net/core/sock.c:1661-1675` rejects values outside `0..=SZ_1G` with `EINVAL`,
then computes the delta. `sock_reserve_memory` at `sock.c:1032-1042` returns
`EOPNOTSUPP` when `!sk_is_tcp(sk)`, including a zero delta. The get branch at
`sock.c:2154-2156` reads the default zero `sk_reserved_mem`, initialized at
`sock.c:2546`. Common set import and get copy rules are at `sock.c:1196-1220`
and `1733-1758,2173-2180`.

The probe uses a new AF_NETLINK/`NETLINK_KOBJECT_UEVENT` socket. The reference
confirmed get `0`, valid sets of `0`, `1`, and `SZ_1G` returning `-95`, and
negative or greater-than-`SZ_1G` values returning `-22` before the family
check. Every failed set leaves the get result zero. The probe also covers
three-byte sets, two-byte/zero/eight-byte gets, bad value and length pointers,
negative set/get lengths, invalid levels, unknown options, and close. Old Rust
returned `-ENOPROTOOPT` for the new option paths; `before/` preserves the raw
reference/old-image logs and intentional `DIFF-FAIL`.

## Implementation

- `rust/net/core/src/netlink.rs` adds `SO_RESERVE_MEM=73` and the pinned
  `SZ_1G` bound.
- `NetlinkSockets::user_socket_option` returns the default zero for
  AF_NETLINK `SO_RESERVE_MEM`.
- `NetlinkSockets::user_set_socket_option` applies the inclusive range check
  first and returns `EOPNOTSUPP` for every in-range value without publishing
  reserved-memory state. The x86 generic set adapter includes the option in
  the common four-byte import path, preserving short-length, pointer-fault,
  and negative-length ordering.
- The existing generic get adapter supplies the zero record and prefix-copy
  behavior. No persistent reserved-memory state was added.
- `rust/net/core/tests/userspace_uevent.rs` covers valid and invalid values,
  unchanged zero state, and invalid levels/options. The live probe covers
  short/zero/overlong records and raw pointer faults.

## Verification state

- Focused net-core `userspace_uevent`: **75/75 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- `cargo fmt --check` passes for `net-core` and `kernel-x86-64`. Net-core
  Clippy is clean. The target-aware x86 Clippy command passes with the same
  35 payload warnings; the normalized 43-diagnostic multiset is unchanged
  from the preceding unsupported-option baseline (`clippy-comparison.txt`).
- Workspace exercise exited `0`: **2,400 passed, 0 failed, 0 ignored** across
  392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input
  identity.
- Direct xtask build exited `0` and produced image
  `0357d502490571a906a69f1b8449c4a9e43fd8cef2204e454764b75caa06b188`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log`
  preserve the build and successful `xtask verify`.
- The complete live differential is `DIFF-PASS` at **841 bytes per side**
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
python3 docs/evidence/smp-locking/netlink-reserve-mem-20261231/compare_reserve.py \
  docs/evidence/smp-locking/netlink-reserve-mem-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-reserve-mem-20261231/rust-after.log.gz
python3 docs/evidence/smp-locking/netlink-reserve-mem-20261231/validate_matrix.py \
  /tmp/opencode/matrix-netlink-reserve-mem-20261231 \
  0357d502490571a906a69f1b8449c4a9e43fd8cef2204e454764b75caa06b188
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded direct boots use QEMU 11.1.4, q35,
`cpu=qemu64`, 2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

Real reserved-memory accounting, memcg charging, page rounding, TCP reserved
memory, other socket families, LSM/security hooks, general socket/sysfs
behavior, global timestamp enablement and `SO_TIMESTAMPING`/PHC, ancillary
delivery, error-queue selection/delivery including `EPOLLPRI`, filter
attachment/detachment, buffer-lock enforcement and other `sk_userlocks`
producers, priority ancillary delivery, exact `sk_rcvbuf`/truesize accounting,
allocation failure/vmalloc fallback, listener RCU/teardown, randomized CRNG,
`SO_PRIORITY` credentials, reuseport accounting and CPU selection, and the
remaining RCU/IRQ/online/SMP gates stay open. Separately, negative-second
`SO_RCVTIMEO`/`SO_SNDTIMEO` logging remains blocked on a live current-task
comm/PID and rate-limit producer; no hard-coded log was substituted.
