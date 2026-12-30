# Netlink `NETLINK_LIST_MEMBERSHIPS` — 2026-12-31

Status: the bounded list-membership operation is implemented through the live
userspace netlink syscall path. The focused tests, full workspace gate, image
verification, complete live differential, and Q35 matrix pass. This does not
claim general socket, sysfs, allocation-failure, or SMP parity; active `smp`
remains `recheck`.

## Source-derived contract and counterexample

Pinned `netlink_getsockopt` handles `SOL_NETLINK`/`NETLINK_LIST_MEMBERSHIPS` at
`net/netlink/af_netlink.c:1754-1828`. It walks the socket's group bitmap in
32-bit words, copies only words that fit in the caller's input buffer, and sets
`opt->optlen` to `ALIGN(BITS_TO_BYTES(nlk->ngroups), sizeof(u32))`. The outer
`do_sock_getsockopt` path at `net/socket.c:2440-2514` writes `optlen` back after
the callback, including after a data-copy fault.

The group count is state, not just the mask. `netlink_realloc_groups` at
`af_netlink.c:923-975` publishes the protocol's group count before membership
validation or a later bind failure. A fresh socket has `ngroups == 0`; a
zero-group bind does not allocate the array, while an invalid membership or a
nonzero-group bind publishes the 32-group array even if the operation later
returns an error (`af_netlink.c:989-1077,1678-1751`).

The previous Rust adapter rejected every non-`SOL_SOCKET` get with
`ENOPROTOOPT`, and its socket record had no group-count state. The scratch probe
therefore showed that the old image had no list operation: valid-length
requests returned `ENOPROTOOPT`. The preserved baseline instead shows Linux
returning the mask and required length,
while Rust returns `-92` and leaves the caller's length unchanged. The baseline
also distinguishes the important short-buffer and fault cases:

- a fresh list returns required length `0`;
- a zero-group bind still returns required length `0`;
- invalid group 0 or 33 returns `EINVAL`, but the following list reports the
  allocated four-byte result;
- lengths 3, 2, and 0 perform no data access and still report required length
  `4` after allocation;
- a bad four-byte destination returns `EFAULT` and writes length `4`;
- a negative input length returns `EINVAL` without changing the length field.

The first probe packaging attempt was not a kernel result: its PIE/debug binary
stopped at the model's initramfs gate. The preserved `before/packaging-rust.log`
records that setup failure; the corrected static, stripped, non-PIE probe is the
one used for the baseline and final comparisons.

## Implementation

- `UserNetlinkSocket` now carries `ngroups` separately from the existing 32-bit
  `groups` mask. Membership and nonzero-group bind paths publish the bounded
  32-group state before later validation or collision errors, preserving the
  pinned failure-side transitions.
- `user_list_memberships` returns a safe snapshot with separate `copy_len` and
  `required_len`. The registered uevent protocol has at most one 32-bit group
  word; larger counts are explicitly unsupported rather than truncated or
  indexed out of bounds.
- `InitSyscallSink::get_socket_option` has a dedicated `SOL_NETLINK` list path.
  It validates only the complete words that fit, performs the bounded user copy,
  and writes the required aligned length after both successful and faulty data
  copies. Negative lengths and descriptor errors retain their existing
  precedence. The unsafe copies use initialized snapshots, checked extents,
  unaligned-safe length access, and no borrow across the user copy.
- Focused regressions cover initial and zero-group state, invalid membership,
  high-bit masks, short/zero inputs, wrong levels, negative lengths, and failed
  bind allocation persistence.

## Verification state

- Focused net-core `userspace_uevent`: **53/53 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
  Net-core Clippy and rustfmt pass. Target `kernel-x86-64` Clippy passes with
  the payload's existing warnings; the host-target invocation is not applicable
  to this `no_std` crate and is not used as evidence.
- The initial workspace launch `65925445f1ec` was a command-form launch error;
  it executed no tests and is preserved as `launch-error-job.json` and the empty
  `launch-error.log`. The corrected workspace job `b7c764bf7265` exited `0`:
  **2,378 passed, 0 failed, 0 ignored** across 392 result groups, with `Exit 0`.
  `RUN-workspace.log.gz`,
  `workspace-inputs.txt`, and `workspace-job.log` preserve the raw result and
  its HEAD/pin/staged-input identity.
- Build job `a14a0a597e74` exited `0` and produced image
  `60712cfb916446d7c2d814b45529a35cc71a67a45cd16e2e3af1919508d6de2c`.
  `build.log`, `build-record.json`, and `build-inputs.txt` preserve the build;
  `verify.log` records successful `xtask verify`.
- The complete normalized reference/candidate transcript is **DIFF-PASS** at
  **794 bytes per side**. `comparison.txt` and the raw logs preserve the exact
  comparison. The pre-change comparison is intentionally `DIFF-FAIL` under
  `before/`.
- Matrix job `a66b159e2fa0` exited `0`: **20/20 DIFF-PASS**. All eight final
  boots reached the completion sentinel and every metadata file names image
  `60712cfb…`. `flag512` required one permitted PIT calibration retry; every
  other boot succeeded on attempt 1. `matrix-job.log`, `matrix-attempts.txt`,
  `matrix-inputs.txt`, and `matrix-logs.tar.gz` preserve the comparisons,
  attempts, raw logs, and image identity.

## Reproduction

```sh
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 docs/evidence/smp-locking/netlink-list-20261231/compare_list.py \
  docs/evidence/smp-locking/netlink-list-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-list-20261231/rust-after.log.gz
```

The probe is built as a static `x86_64-unknown-none` init with
`-C relocation-model=static -C debuginfo=0 -C strip=symbols` and
`-C link-arg=-Ttext=0x200000`, then packed as `probe-initramfs.cpio.gz`. The
recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`, 2048 MiB, four CPUs, and
`console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only the bounded list-membership get and the group-count
transitions needed by its caller. Other netlink flag options and their delivery
semantics, general socket families/options and sysfs, allocation-failure and
vmalloc fallback, partial user-copy fault behavior, larger group-count
protocols, listener RCU/teardown, randomized CRNG, and the remaining
RCU/IRQ/online/SMP gates stay open. No general socket/sysfs or SMP completion
claim is supported.
