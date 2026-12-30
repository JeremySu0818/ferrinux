# Bounded AF_NETLINK `SO_ZEROCOPY`/`SO_TXREHASH` options — 2026-12-31

Status: the pinned unsupported-family get/set results and generic socket-option
ABI routing are implemented in the live AF_NETLINK path. Focused tests, the
full workspace exercise, image verification, the complete live differential,
and the pinned-QEMU matrix pass. This is not a general socket, zerocopy, TCP
retransmit, credential, allocator, or SMP implementation. Active `smp` remains
`recheck` and all unrelated gates remain open.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:102,131` defines `SO_ZEROCOPY=60` and
`SO_TXREHASH=74`. The set branches at `net/core/sock.c:1276-1287` and
`1598-1613` reject AF_NETLINK with `EOPNOTSUPP` after the common four-byte
import. The get branches at `sock.c:2126-2128` and `2158-2164` respectively
read the default false `SOCK_ZEROCOPY` flag and reject non-TCP sockets with
`EOPNOTSUPP` before producing or copying a value. The common get length and
copy rules are at `sock.c:1733-1758` and `2173-2180`.

The probe uses a new `AF_NETLINK`/`NETLINK_KOBJECT_UEVENT` socket and checks
signed values `0`, `1`, `-1`, and `2`, short set/get lengths, bad value and
length pointers, negative lengths, and close. The reference predicts and
observes `SO_ZEROCOPY` get `0`, both sets `-95`, short sets `-22`, bad
`SO_ZEROCOPY` value copy `-14`, and bad `SO_TXREHASH` value get `-95` (not
`-14`, because the non-TCP branch precedes the copy). The original incorrect
`T_BAD_GET=-14` expectation is retained as `counterexample-original.md`; the
corrected derivation is `counterexample.md`. The old Rust image returned
`-ENOPROTOOPT` (`-92`) for these option paths; `before/` preserves the raw
reference/old-image logs and intentional `DIFF-FAIL`.

## Implementation

- `rust/net/core/src/netlink.rs` adds the two pinned UAPI constants.
- `NetlinkSockets::user_socket_option` returns zero for AF_NETLINK
  `SO_ZEROCOPY` and `EOPNOTSUPP` for `SO_TXREHASH`.
- `NetlinkSockets::user_set_socket_option` rejects both options with
  `EOPNOTSUPP` without publishing state. The x86 generic set adapter includes
  both options in the common four-byte import path, preserving short-length,
  pointer-fault, and negative-length ordering.
- The existing generic get adapter supplies the zero four-byte record and
  prefix-copy behavior for `SO_ZEROCOPY`; the `SO_TXREHASH` error returns
  before a value copy. No persistent zerocopy or retransmit state was added.
- `rust/net/core/tests/userspace_uevent.rs` covers signed values, invalid
  levels/options, and unchanged zero state. The live probe covers the raw
  pointer and short/negative-length cases.

## Verification state

- Focused net-core `userspace_uevent`: **74/74 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- `cargo fmt --check` passes for `net-core` and `kernel-x86-64`. Net-core
  Clippy is clean. The target-aware x86 Clippy command passes with the same
  35 payload warnings; the normalized 43-diagnostic multiset is unchanged
  from the preceding peer-name baseline (`clippy-comparison.txt`).
- Workspace exercise exited `0`: **2,399 passed, 0 failed, 0 ignored** across
  392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input
  identity.
- Direct xtask build exited `0` and produced image
  `fc4f89599c17e1caee61b46bb3b9141c29906709b56f4ca705dd570b3c21993b`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log`
  preserve the build and successful `xtask verify`.
- The complete live differential is `DIFF-PASS` at **1,207 bytes per side**
  (`comparison.txt` and raw after-logs), including the corrected
  `T_BAD_GET=-95` case. The reference self-comparison also passes.
- The final matrix used QEMU **11.1.4**, q35, `cpu=qemu64`, four CPUs, and the
  immutable candidate image. It passed **20/20 DIFF-PASS**, with all eight
  final logs completed on attempt 1 and no retries. `matrix-job.log`,
  `matrix-attempts.txt`, `matrix-inputs.txt`, `matrix-validation.txt`, and
  `matrix-logs.tar.gz` preserve the result and input identity. An earlier
  invocation with host QEMU 11.2.0 was stopped for the documented ATAPI
  identity drift; its logs are retained under `matrix-invalid-qemu/` and are
  not used for the passing result.

## Reproduction

```sh
cd rust
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
cargo test --locked -p kernel-syscall --test syscall_cells
cargo test --release --locked -p kernel-syscall --test syscall_cells
cd ..
python3 docs/evidence/smp-locking/netlink-unsupported-options-20261231/compare_unsupported.py \
  docs/evidence/smp-locking/netlink-unsupported-options-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-unsupported-options-20261231/rust-after.log.gz
python3 docs/evidence/smp-locking/netlink-unsupported-options-20261231/validate_matrix.py \
  /tmp/opencode/matrix-netlink-unsupported-options-20261231 \
  fc4f89599c17e1caee61b46bb3b9141c29906709b56f4ca705dd570b3c21993b
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded direct boots use QEMU 11.1.4, q35,
`cpu=qemu64`, 2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

Real zerocopy and TCP retransmit behavior, other socket families, LSM/security
hooks, general socket/sysfs behavior, global timestamp enablement and its
workqueue/static-key state, `SO_TIMESTAMPING` records and PHC binding,
timestamp generation and ancillary delivery, error-queue selection/delivery
including `EPOLLPRI`, filter attachment/detachment, buffer-lock enforcement
and other `sk_userlocks` producers, priority ancillary delivery, exact
`sk_rcvbuf`/truesize accounting, allocation failure/vmalloc fallback, listener
RCU/teardown, randomized CRNG, `SO_PRIORITY` credentials, reuseport accounting
and CPU selection, and the remaining RCU/IRQ/online/SMP gates stay open.
