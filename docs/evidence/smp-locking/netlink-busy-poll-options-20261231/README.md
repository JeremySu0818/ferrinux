# Bounded busy-poll preference/budget options — 2026-12-31

Status: bounded AF_NETLINK `SO_PREFER_BUSY_POLL` and `SO_BUSY_POLL_BUDGET`
implementation verified on image `4a7971d3…`. No general socket, runtime
busy-poll scheduler, netns sysctl, user-namespace, or SMP parity is claimed.

## Source-derived contract

Pinned `include/uapi/asm-generic/socket.h` defines option 69 as
`SO_PREFER_BUSY_POLL` and option 70 as `SO_BUSY_POLL_BUDGET`; the reference
configuration enables `CONFIG_NET_RX_BUSY_POLL`. In `net/core/sock.c`:

- `SO_PREFER_BUSY_POLL` stores `valbool`; nonzero input requires
  `sockopt_capable(CAP_NET_ADMIN)`, while zero clears for any credential.
- `SO_BUSY_POLL_BUDGET` first compares the signed input with the current u16
  budget and requires `CAP_NET_ADMIN` for growth. Only then does it reject
  negative or greater-than-`U16_MAX` input with `EINVAL`. Thus an unprivileged
  oversized positive input returns `EPERM`, while a negative input that does
  not exceed the current budget returns `EINVAL`.
- The get switch returns `sk_prefer_busy_poll` but has no budget case, so budget
  get returns `ENOPROTOOPT`. Both fields are zero-initialized by socket
  allocation.

The implementation adds the two constants and per-socket fields in
`rust/net/core/src/netlink.rs`, credential-aware setters and preference get in
`rust/net/core/src/uevent.rs`, and the common four-byte credential-aware syscall
adapter in `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`. No scheduler or
runtime sysctl producer is added.

## Probe and controls

The static init uses two AF_NETLINK/`NETLINK_KOBJECT_UEVENT` sockets. It checks
root boolean normalization and invalid budget writes, drops UID to 1000, then
checks unprivileged clearing/denial, repeated denied budget growth, negative and
oversized error precedence, equal/lower budget transitions, invalid-write
preservation, per-socket independence, short records, pointer faults, and the
unsupported budget get. Expected observations come from the pinned source and
the preserved reference execution, not from the Rust implementation.

`reference.log.gz` and metadata preserve QEMU 11.1.4. The pre-implementation
image `bc6feb26…` returns `ENOPROTOOPT` for the new paths and is preserved as
`before-rust.log.gz`. `reference-self-comparison.txt` passes at 1,791 bytes per
side; `before-comparison.txt` records the intentional differential failure.

## Verification state

- Focused debug tests pass, including the new `busy_poll_options` target and the
  existing userspace/syscall controls.
- Release affected suites pass 361 tests in 80 groups with 0 failed/ignored;
  net-core Clippy is clean and target Clippy retains the existing 35 warnings.
- Build job `3e26350313ea` produced image
  `4a7971d3605c4d30b179fc9960ea65995f22d08a3d29481299c078c1c33e3f27`;
  `xtask verify` passed. The final live probe reached its completion marker and
  `comparison.txt` reports `DIFF-PASS` at 1,791 bytes per side.
- Workspace job `ded2eabdc163` passed 2,434 tests in 399 result groups with 0
  failed and 0 ignored; `workspace.log.gz` and `workspace-validation.txt` preserve
  the original log and matching input identity.
- Matrix job `83d531e495c2` passed all 20 `DIFF-PASS` checks; all eight boots
  reached the model on attempt 1 with no retries. `matrix-validation.txt`,
  `matrix-validation.meta`, `matrix-logs.tar.gz`, and `matrix-job.log.gz` preserve
  the result and raw evidence.

## Remaining boundaries

Runtime netns busy-poll sysctl mutation and actual scheduling, other socket
families, general socket/sysfs behavior, user namespaces, LSM/audit effects,
and full RCU/IRQ/online/SMP behavior remain open. The budget has no generic get
operation in the pinned path; its state is observed through subsequent set
results rather than a fabricated readback.
