# Bounded AF_NETLINK `SO_SNDBUFFORCE` option — 2026-12-31

Status: bounded AF_NETLINK `SO_SNDBUFFORCE` implementation verified on image
`4a4b7392…`. No general socket, scheduler, runtime sysctl, user-namespace, or
SMP parity is claimed.

## Source-derived contract

Pinned `include/uapi/asm-generic/socket.h` defines `SO_SNDBUFFORCE=32`. In
`net/core/sock.c`, the force branch requires `sockopt_capable(CAP_NET_ADMIN)`
before clamping negative input to zero. It then jumps to `set_sndbuf` **after**
the ordinary `SO_SNDBUF` `sysctl_wmem_max` clamp. Consequently the force path
applies only the `INT_MAX/2` cap, doubling, and `SOCK_MIN_SNDBUF` minimum; it must
not reuse the ordinary wmem_max clamp. The force option has no generic get case
and returns `ENOPROTOOPT`; the existing `SO_SNDBUF` get path returns the resulting
`sk_sndbuf`.

The implementation adds the constant and a force-specific normalization/helper
in `rust/net/core/src/uevent.rs`, plus the common four-byte credential-aware
syscall adapter in `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`. Ordinary
`SO_SNDBUF` normalization is unchanged. Sender wakeup/scheduler behavior remains
outside this bounded state model.

## Probe and controls

The static init creates two AF_NETLINK/`NETLINK_KOBJECT_UEVENT` sockets. It first
checks ordinary `SO_SNDBUF(INT_MAX) = 8388608`, then checks force values `0`, `1`,
`64`, `1000`, `-1`, and `INT_MAX`; the last produces `2147483646`, distinguishing
the skipped wmem_max clamp. It drops UID to 1000 and verifies that force sets of
`1000`, `-1`, and `0` all return `EPERM` without changing the buffer, checks a
second socket's independence, short records, bad pointers, invalid levels, and
short/zero/overlong gets. The focused host regression also drives a 5,000-byte
send through the real send/receive path: it fails at the forced minimum buffer
and succeeds after a larger forced buffer is committed.

The original probe and raw controls are retained under `superseded/v1/`.
`reference.log.gz` and metadata preserve the final v2 QEMU 11.1.4 boot. The
pre-implementation image `260f0091…` returns `ENOPROTOOPT` for the force path and
is preserved as `before-rust.log.gz`. `reference-self-comparison.txt` passes at
1,489 bytes per side; `before-comparison.txt` records the intentional differential
failure.

## Verification state

- Focused debug tests pass, including the new `sndbuf_force` target and neighboring
  mark, busy-poll, priority/debug, userspace, and syscall controls.
- Release affected suites pass 363 tests in 82 groups with 0 failed/ignored;
  net-core Clippy is clean and target Clippy retains the existing 35 warnings.
- Build job `554f6e3fbaf6` produced image
  `4a4b7392afd09dd2a9767be3d45a5735a53dbcc96aa69d9008f7a808b0d5f659`;
  `xtask verify` passed. The final live probe reached its completion marker and
  `comparison.txt` reports `DIFF-PASS` at 1,489 bytes per side.
- Workspace job `8767f4278396` passed 2,436 tests in 401 result groups with 0
  failed and 0 ignored; `workspace.log.gz` and `workspace-validation.txt` preserve
  the original log and matching input identity.
- Matrix job `30c7f412b770` passed all 20 `DIFF-PASS` checks; all eight boots
  reached the model on attempt 1 with no retries. `matrix-validation.txt`,
  `matrix-validation.meta`, `matrix-logs.tar.gz`, and `matrix-job.log.gz` preserve
  the result and raw evidence.

## Remaining boundaries

Runtime netns send-buffer sysctl mutation and sender wakeup/scheduling, exact
receive-buffer accounting, other socket families, general socket/sysfs behavior,
user namespaces, LSM/audit effects, and full RCU/IRQ/online/SMP behavior remain
open. `SO_RCVBUFFORCE` is not implemented because its receive-buffer producer and
accounting are not present.
