# Explicit netlink unicast — 2026-12-31

Status: **partial explicit-unicast implementation with live differential,
workspace and Q35 matrix evidence; not general destination, socket/sysfs or SMP
completion**. The active `smp` obligation remains `recheck`.

## Source-derived contract

Pinned `netlink_sendmsg` accepts a `sockaddr_nl` destination, autobinds an
unbound sender, checks the send-buffer limit, allocates/copies the skb, and
calls `netlink_unicast` (`net/netlink/af_netlink.c:1848-1935`). A missing peer
returns `ECONNREFUSED` (`af_netlink.c:1163-1180`). User-to-user delivery queues
the original skb without invoking the kernel uevent parser or appending a
SEQNUM; `netlink_recvmsg` reports the sender port ID and destination group in
the source `sockaddr_nl` (`af_netlink.c:1937-2022`).

The Rust implementation adds sender `portid` metadata to `UeventMessage`, a
`new_from` constructor, and `user_unicast_scattered`/`uevent_unicast` in
`net-core`. The init receive path writes that port ID to `SockAddrNl.pid`.
The existing inline queue owns raw messages up to `UEVENT_MESSAGE_SIZE`.
Larger user datagram storage is not implemented and returns `ENOMEM` rather
than reporting a fabricated delivery; that limitation remains an open gate.

## Counterexample and repair

A two-socket probe binds port 100 as receiver and port 200 as sender, then sends
a 49-byte raw netlink packet from 200 to 100. Before the repair, pinned Linux
returned `UNICAST_SEND=49`, `UNICAST_RECV=49`, and delivered the original packet;
the previous Rust image returned `UNICAST_SEND=-95` and `UNICAST_RECV=-11`.
The original logs are in `superseded/reference-before.log.gz` and
`superseded/rust-before.log.gz`. The failed field-name build is preserved in
`superseded/build-field-error.log`.

## Candidate and checks

- Build job `44e75fcc15ed` exited 0. `build.log` and `build-record.json` record
  image `d0ad8610d91b65e2d118ee5f2241090f8783d5f5476d9607642e996065df3a66`.
  `verify.log` records a successful `xtask verify` for that image.
- Workspace job `3966be292cdc` exited 0. The original `RUN-unicast.log.gz` has
  392 result groups: **2,343 passed, 0 failed, 0 ignored**, and `Exit 0`. Its
  header records base `f15172525448d84676773eadfb6ee7d5ae6f6059`, the required
  Linux pin, and the three staged Rust inputs. `workspace-job.log` preserves
  the wrapper result.
- Focused `net-core` `userspace_uevent` tests pass 20/20 in debug and release,
  including raw-byte delivery, sender metadata, missing peers, and the explicit
  large-storage failure. `arch-x86-mm` tests pass 10/10. Clippy and changed-
  crate rustfmt checks pass.
- The live Q35 differential uses the same initramfs
  (`e8423b29d68995dd64020fb70b8a236123f6a8fc33ed33d22bcab28b1b6a5c95`) and
  QEMU 11.1.4, qemu64, 2048 MiB, four CPUs, and
  `console=ttyS0 panic=-1 nokaslr`. `reference.log.gz` and `rust.log.gz` are the
  byte-preserved serial logs. `comparison.txt` is `DIFF-PASS`: the raw 49-byte
  payloads match exactly, send/receive/close results match, and neither payload
  contains an invented SEQNUM.
- Matrix job `01a810268fea` exited 0: **20/20 DIFF-PASS**, with eight boots and
  one attempt per boot. `matrix-job.log` and `matrix-logs.tar.gz` preserve the
  result, raw serial logs and metadata; their kernel hash is the image above.

## Reproduction

```sh
cargo run --locked -p xtask -- build --milestone netlink-unicast-fix-20261231 --record /tmp/opencode/netlink-unicast-fix-build-record.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 tools/tests/context.py --exercise docs/evidence/smp-locking/netlink-unicast-20261231/RUN-unicast.log.gz
python3 compare_unicast.py reference.log rust.log
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-unicast-fix-20261231
```

Decompress the `.log.gz` artifacts before running the comparison script. The
probe is a static `x86_64-unknown-none` init linked with
`-C link-arg=-Ttext=0x200000`.

## Remaining gates

This unit covers explicit unicast to an existing peer within the bounded inline
queue. Larger user datagrams, connected sockets and `connect`, multicast and
combined destination masks, general socket families/options, blocking waits,
full skb allocation and congestion, arbitrary-size ACK storage, listener
RCU/teardown, sysfs show/store and synthetic events, and the other SMP/RCU/IRQ/
online/type-2 gates remain open. The passing matrix establishes only the
recorded boot comparisons, not general destination or SMP parity.
