# Explicit group-1 multicast — 2026-12-31

Status: **partial multicast implementation with live differential and workspace
evidence; not general destination, socket/sysfs or SMP completion**. The active
`smp` obligation remains `recheck`.

## Source-derived contract

For a destination with a nonzero group mask, pinned `netlink_sendmsg` performs
`netlink_broadcast` before `netlink_unicast` (`net/netlink/af_netlink.c:1926-1934`).
The broadcast excludes the sender socket and the destination port ID, while the
unicast leg preserves the original skb and its destination group metadata
(`af_netlink.c:1417-1596,1354-1389`). A zero destination port ID continues into
the kernel input path; a nonzero port ID performs the user unicast leg.

The Rust implementation adds `user_multicast_scattered` and `user_broadcast`
for the registered group 1, with sender and destination exclusion and bounded
inline storage. The unicast leg now carries the destination group as well as
the sender port ID. Other group masks, connected-socket state, and larger user
datagram storage remain open.

## Counterexample and repair

A three-socket probe binds destination A to port 100/group 1, observer B to
port 101/group 1, and sender to port 200/group 1. Sending to A with group mask
1 produces one raw multicast delivery to B and one raw unicast delivery to A;
A is excluded from the multicast leg and the sender is excluded as well. Before
the repair, pinned Linux returned `UNICAST_SEND=49`, `UNICAST_RECV=49`, and
`MULTICAST_RECV_B=49`; Rust returned `UNICAST_SEND=-95` and both receives
`-EAGAIN`. The original logs are in `superseded/reference-before.log.gz` and
`superseded/rust-before.log.gz`.

## Candidate and checks

- Build job `878385e0dab3` exited 0. `build.log` and `build-record.json` record
  image `60d65248f6868847133deea34a60314e3fac03b7cb94b96dcc1bef6845acae9b`.
  `verify.log` records a successful `xtask verify` for that image.
- Workspace job `64c84a69230e` exited 0. The original `RUN-multicast.log.gz`
  has 392 result groups: **2,344 passed, 0 failed, 0 ignored**, and `Exit 0`.
  Its header records base `4a4de0cd9ac494918cd0f423e4bcdfa5d36f86d4`, the
  required Linux pin, and the two staged Rust inputs. `workspace-job.log`
  preserves the wrapper result.
- Focused `net-core` `userspace_uevent` tests pass 21/21 in debug and release,
  including multicast/unicast ordering, sender and destination exclusion, raw
  bytes, and source group metadata. Pure unicast also remains `DIFF-PASS` after
  the metadata change (`unicast-recheck-comparison.txt`).
- The live Q35 differential uses the same initramfs
  (`129b258c799fe01b123f5a500a708588d48e7ed54996078e64adb2df8bf213e2`) and
  QEMU 11.1.4, qemu64, 2048 MiB, four CPUs, and
  `console=ttyS0 panic=-1 nokaslr`. `reference.log.gz` and `rust.log.gz` are the
  byte-preserved serial logs. `comparison.txt` is `DIFF-PASS`: both raw 49-byte
  payloads match exactly, all send/receive/close results match, and neither
  payload contains an invented SEQNUM.
- Matrix job `cc11dfcd6b9f` exited 0: **20/20 DIFF-PASS**. `reg2048` required
  the documented second PIT-flake attempt; the other seven boots passed on the
  first attempt. `matrix-job.log` and `matrix-logs.tar.gz` preserve the result,
  retry logs, raw serial logs and metadata; their kernel hash is the image above.

## Reproduction

```sh
cargo run --locked -p xtask -- build --milestone netlink-multicast-20261231 --record /tmp/opencode/netlink-multicast-build-record.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 tools/tests/context.py --exercise docs/evidence/smp-locking/netlink-multicast-20261231/RUN-multicast.log.gz
python3 compare_multicast.py reference.log rust.log
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-multicast-20261231
```

Decompress the `.log.gz` artifacts before running the comparison script. The
probe is a static `x86_64-unknown-none` init linked with
`-C link-arg=-Ttext=0x200000`.

## Remaining gates

This unit covers group-1 multicast within the bounded inline queue, followed by
the requested unicast or kernel-input leg. Larger user datagrams, connected
sockets and `connect`, other group masks, general socket families/options,
blocking waits, full skb allocation and congestion, arbitrary-size ACK storage,
listener RCU/teardown, sysfs show/store and synthetic events, and the other
SMP/RCU/IRQ/online/type-2 gates remain open. The passing workspace and live
checks do not establish general destination or SMP parity.
