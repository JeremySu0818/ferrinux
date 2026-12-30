# Netlink membership and group-mask repair — 2026-12-31

Status: **bounded membership and 32-bit group-mask repair implemented with live,
workspace and Q35 matrix evidence**. This does not claim general
socket, sysfs, large-datagram, CRNG, or SMP parity. The active `smp` obligation
remains `recheck`.

## Source-derived contract and counterexample

`__netlink_kernel_create` gives the uevent protocol 32 group slots
(`net/netlink/af_netlink.c:2059-2062,2079-2087`), even though its kobject
producer emits only group 1 (`lib/kobject_uevent.c:773-786`). `netlink_bind`
masks only to that protocol bitmap (`af_netlink.c:1005-1017`); it does not reduce
the mask to group 1. `netlink_setsockopt` accepts membership group indices 1
through 32, updates the subscription bit without replacing the port ID or queue,
and permits an unbound socket to retain a mask for `getname`
(`af_netlink.c:1664-1751`). A later bind replaces that mask with the bind
address's mask.

The previous Rust model incorrectly cleared all bind bits except group 1 and
ignored user multicast for every other group. The preserved probe shows Linux
returning success for unbound and bound add/drop, preserving group 2 on rebind,
and delivering group-2 multicast; Rust returned `ENOSYS` for setsockopt, cleared
the rebind mask, and suppressed that delivery. The original probe, initramfs,
exits, and raw logs are in `superseded/`.

A second precedence probe distinguishes error ordering: a wrong level returns
`ENOPROTOOPT` before an invalid option pointer is read, while an unknown option
name returns `EFAULT` after the pointer read. The first candidate returned
`EFAULT` for both. Its logs and the precedence counterexample are preserved under
`superseded/candidate-1/` and `superseded/precedence/`.

This also corrects the earlier group-mask interpretation recorded in
`docs/evidence/smp-locking/netlink-groups-20261231/README.md`: its unicast
control remains useful, but its "unknown groups cleared" description is not a
valid general contract.

## Implementation

- Bind preserves the complete `u32` group mask. User multicast matches listener
  subscriptions against the message's group mask; kernel-generated uevent
  broadcasts remain group-1-specific.
- `user_setsockopt` implements `SOL_NETLINK` add/drop membership for groups 1
  through 32, including unbound state, idempotent retries, and explicit
  `ENOPROTOOPT`/`EINVAL` errors. The payload resolves fd first, rejects negative
  lengths, checks the level before reading the option pointer, imports four bytes
  only when `optlen >= 4`, and does not read short option pointers.
- Focused net-core tests pass **34/34** in debug and release, including unbound
  and bound membership, group-2 multicast/drop, and the corrected bind mask.
  Kernel-syscall tests pass **7/7** in both profiles. Target Clippy passes with
  the payload's existing warnings.

## Verification state

- Build job `f5ab4b47d80f` exited 0. `build.log`, `build-record.json`, and
  `build-inputs.txt` record image
  `1972f48b9b3345a60412c6926386d09247cf8ba4df822fb047af4fb7cfdada29`;
  `verify.log.gz` records successful `xtask verify`.
- Workspace job `86c9ef6810da` exited 0. `RUN-membership.log.gz` contains 392
  result groups: **2,357 passed, 0 failed, 0 ignored**, and `Exit 0`; its header
  matches the six staged Rust inputs. `workspace-job.log` preserves the wrapper
  result.
- The complete membership differential is `DIFF-PASS`, including wrong-level and
  unknown-option bad-pointer precedence. The autobind/unicast control, complete
  getname transcript, and autobind unique-negative-port-ID comparison also remain
  `DIFF-PASS` on this image.
- Matrix job `67d7ccbd1d13` exited 0: **20/20 DIFF-PASS**, with one attempt per
  boot and no retries. All eight raw logs reached completion without a model
  panic; every metadata file names the image above. `matrix-job.log` and
  `matrix-logs.tar.gz` preserve comparisons, attempts, raw logs, and metadata.

## Reproduction

```sh
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 compare_membership.py reference.log rust.log
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-membership-final-20261231
```

Decompress the `.log.gz` artifacts before running the comparison script.

## Remaining gates

This unit does not close general socket families/options, sysfs show/store and
synthetic events, large user datagram ownership, listener RCU/teardown,
randomized CRNG selection, or full RCU/IRQ/online/SMP gates. Large datagrams
still require an owned allocation and lifetime design; the inline queue must not
simply be enlarged.
