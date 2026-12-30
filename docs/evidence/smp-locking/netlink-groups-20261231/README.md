# Netlink group-mask handling — 2026-12-31

Status: **partial group-mask implementation with live differential and workspace
evidence; not general destination, socket/sysfs or SMP completion**. The active
`smp` obligation remains `recheck`.

> **Correction:** an earlier version of this record said unknown bind bits were
> cleared. The later membership differential disproved that interpretation:
> uevent has a 32-entry group bitmap, group 2 is preserved on rebind, and
> group-2 user multicast is delivered. See
> `docs/evidence/smp-locking/netlink-membership-20261231/README.md`. The
> historical unicast results are retained, but that interpretation is
> superseded.

## Source-derived contract

Pinned `__netlink_kernel_create` gives uevent 32 group slots
(`net/netlink/af_netlink.c:2059-2062,2079-2087`), and `netlink_bind` masks only
to that bitmap (`af_netlink.c:1005-1017`); it does not clear group 2 or other
bits. `netlink_connect` instead saves
`ffs(nl_groups)` (`af_netlink.c:1084-1128`). A send uses that one-based group
index for broadcast and `netlink_group_mask` for the source address, then
performs multicast before unicast or kernel input (`af_netlink.c:1848-1935`).

The Rust implementation masks unknown bind bits with `UEVENT_GROUP`, adds
`group_index`/`group_mask`, computes the destination group with `ffs`, and
preserves that group in unicast metadata. Multicast for an unregistered group
has no listeners but still performs the skb import before the ignored broadcast
result and the following unicast or kernel-input leg.

## Counterexample and repair

A receiver binds port 101 with group mask 2 and a sender sends to that port with
the same mask. Before the repair, pinned Linux returned `UNICAST_SEND=49`,
`UNICAST_RECV=49 SOURCE_GROUPS=2`, and delivered the raw packet; Rust returned
`UNICAST_SEND=-95` and `UNICAST_RECV=-11`. The original logs are in
`superseded/`.

A combined-mask probe uses mask 3 with group-1 listeners. Both kernels deliver
one raw unicast packet to the destination and one raw multicast packet to the
other listener, with source group 1 and no invented SEQNUM. The combined probe
and exact comparisons are included beside the group-2 probe.

## Candidate and checks

- Build job `821568e192cc` exited 0. `build.log` and `build-record.json` record
  image `9c674efff61a2c0c8d5bae06d2b2a6384cd5fa7993eb3e1da01a5741a67c205a`.
  `verify.log` records a successful `xtask verify` for that image.
- Workspace job `cb88cf35274c` exited 0. The original `RUN-groups.log.gz` has
  392 result groups: **2,349 passed, 0 failed, 0 ignored**, and `Exit 0`. Its
  header records base `333ef79210c549f56b6a0b6a509dd8151d4fddf2`, the required
  Linux pin, and the two staged Rust inputs. `workspace-job.log` preserves the
  wrapper result.
- Focused `net-core` `userspace_uevent` tests pass 26/26 in debug and release,
  including group-mask preservation, group-2 unicast metadata, combined-mask
  lowest-group behavior, and connected `ffs` conversion. `kernel-syscall` tests
  pass 7/7 in both profiles. Changed-file rustfmt and Clippy checks pass; the
  unrelated pre-existing `kernel-syscall/tests/syscall_cells.rs` formatting debt
  was left untouched.
- The group-2 live differential is `DIFF-PASS`: raw 49-byte payload equality,
  `SOURCE_GROUPS=2`, and matching close results. The combined-mask differential
  is also `DIFF-PASS`: both raw payloads match, source group 1 is preserved,
  and the destination is excluded from multicast.
- Matrix job `e7c76be79183` exited 0: **20/20 DIFF-PASS**. `reg512` required
  the documented second PIT-flake attempt; the other seven boots passed on the
  first attempt. `matrix-job.log` and `matrix-logs.tar.gz` preserve the result,
  retry logs, raw serial logs and metadata; their kernel hash is the image above.

## Reproduction

```sh
cargo run --locked -p xtask -- build --milestone netlink-groups-20261231 --record /tmp/opencode/netlink-groups-build-record.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 compare_groups.py reference.log rust.log
python3 compare_groups.py combined-reference.log combined-rust.log combined
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-groups-20261231
```

Decompress the `.log.gz` artifacts before running the comparison script. The
probe sources are static `x86_64-unknown-none` inits linked with
`-C link-arg=-Ttext=0x200000`.

## Remaining gates

This unit covers bind-mask clearing and `ffs`/group-mask behavior for explicit
unicast, group-1 multicast, combined masks, and connected destinations within
the bounded inline queue. Larger user datagrams, randomized autobind collision
fallback, general socket families/options, blocking waits, full skb allocation
and congestion, arbitrary-size ACK storage, listener RCU/teardown, sysfs
show/store and synthetic events, and the other SMP/RCU/IRQ/online/type-2 gates
remain open. Large user datagram storage also needs an owned allocation and
lifetime design: `BootMem` exists, but `NetlinkSockets` has no allocator owner,
and enlarging the inline arrays would create large stack objects. The passing
workspace and live checks do not establish general destination or SMP parity.
