# Bounded AF_NETLINK `SO_MARK` option — 2026-12-31

Status: bounded AF_NETLINK `SO_MARK` implementation verified on image
`260f0091…`. No general socket, route-cache, runtime scheduling, user-namespace,
or SMP parity is claimed.

## Source-derived contract

Pinned `include/uapi/asm-generic/socket.h` defines `SO_MARK=36`, and
`include/net/sock.h` defines `sk_mark` as a u32. In `net/core/sock.c`, the set
branch requires `CAP_NET_RAW` or `CAP_NET_ADMIN` in `sock_net(sk)->user_ns` and
then calls `__sock_set_mark`; the value is stored with its u32 bit pattern. The
get branch returns that field through the generic four-byte record. A changed
mark also calls `sk_dst_reset` in the pinned helper.

The bounded AF_NETLINK connect/send path uses `nlk->dst_portid` and
`nlk->dst_group` directly and has no `sk_dst_cache` producer. The implementation
therefore preserves those saved destination fields and does not invent a route
cache. Generic `sk_dst_cache`/TX-queue reset parity remains an explicit open
gate; the connected-peer control verifies the behavior of the implemented
AF_NETLINK path rather than claiming full route-cache parity.

The implementation adds the constant and per-socket `mark` field in
`rust/net/core/src/netlink.rs`, the credential-aware setter and get arm in
`rust/net/core/src/uevent.rs`, and the common four-byte credential-aware syscall
adapter in `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.

## Probe and controls

The static init creates two AF_NETLINK/`NETLINK_KOBJECT_UEVENT` sockets and
connects the first to port ID 1234 with group 1. It checks the initial mark,
root values `0`, `1`, `42`, `-1`, and `INT_MAX` (the host regression also covers
`INT_MIN`), peer preservation across mark changes, then drops UID to 1000. Unprivileged
sets of `7`, `-1`, and `0` must all return `EPERM` without changing the mark or
peer. It also checks per-socket independence, short records, bad pointers,
invalid levels, and short/zero/overlong gets.

`reference.log.gz` and metadata preserve QEMU 11.1.4. The pre-implementation
image `4a7971d3…` returns `ENOPROTOOPT` for the new paths and is preserved as
`before-rust.log.gz`. `reference-self-comparison.txt` passes at 1,409 bytes per
side; `before-comparison.txt` records the intentional differential failure.

## Verification state

- Focused debug tests pass, including the new `mark` target and neighboring
  busy-poll, priority/debug, userspace, and syscall controls.
- Release affected suites pass 362 tests in 81 groups with 0 failed/ignored;
  net-core Clippy is clean and target Clippy retains the existing 35 warnings.
- Build job `cdde774bddaa` produced image
  `260f0091f04a9baa7af835035134871709f535e7e734b72dc0a71fadc5ad951f`;
  `xtask verify` passed. The final live probe reached its completion marker and
  `comparison.txt` reports `DIFF-PASS` at 1,409 bytes per side.
- Workspace job `4cf3f4a38949` passed 2,435 tests in 400 result groups with 0
  failed and 0 ignored; `workspace.log.gz` and `workspace-validation.txt` preserve
  the original log and matching input identity.
- Matrix job `ed25fba75108` passed all 20 `DIFF-PASS` checks; all eight boots
  reached the model on attempt 1 with no retries. `matrix-validation.txt`,
  `matrix-validation.meta`, `matrix-logs.tar.gz`, and `matrix-job.log.gz` preserve
  the result and raw evidence.

## Remaining boundaries

Generic route-cache/TX-queue reset behavior, runtime scheduling, other socket
families, general socket/sysfs behavior, user namespaces, LSM/audit effects,
and full RCU/IRQ/online/SMP behavior remain open. No destination-cache or
route-cache producer is fabricated for the bounded AF_NETLINK path.
