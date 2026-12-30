# Connected netlink sockets — 2026-12-31

Status: **partial connected-socket implementation with live differential
evidence; not general destination, socket/sysfs or SMP completion**. The active
`smp` obligation remains `recheck`.

## Source-derived contract

Pinned `netlink_connect` (`net/netlink/af_netlink.c:1084-1128`) handles
`AF_UNSPEC` disconnect, validates `AF_NETLINK`, autobinds an unbound socket,
and saves `dst_portid` plus `ffs(nl_groups)`. `netlink_sendmsg` uses those saved
values when `msg_namelen` is zero (`af_netlink.c:1872-1889`). `netlink_unicast`
rejects a connected destination whose saved peer differs from the sender
(`af_netlink.c:1163-1180`). The x86-64 syscall number is 42.

The Rust implementation adds `connected`, `dst_portid`, and `dst_group` to
`UserNetlinkSocket`, syscall-42 routing, `user_connect`, and
`user_connected_destination`. Null-name sends resolve the saved destination;
explicit `msg_name` values continue to override it. `AF_UNSPEC` clears the saved
state. The unicast path rejects a connected peer mismatch with
`ECONNREFUSED` while allowing the matching peer.

## Counterexamples and repairs

A sender bound to port 200 connects to port 100 and then sends with a null
`msg_name`. Before the repair, pinned Linux returned `CONNECT=0`,
`UNICAST_SEND=49`, and delivered the original raw packet without a SEQNUM; the
previous Rust image returned `CONNECT=-38` and incorrectly produced a kernel
uevent with `SEQNUM=91`. The original logs are in `superseded/`.

A second three-socket probe connects A (port 100) to B (port 200), then sends
from C (port 300) to A. Linux returns `PEER_CONNECT=0`, `PEER_SEND=-111`, and
`PEER_ALLOWED=49` for B's matching send; Rust returned `PEER_CONNECT=-38` and
incorrectly accepted C's send. The peer probe and logs are also in
`superseded/`.

A final disconnect probe uses the two-byte `AF_UNSPEC` address form. Both
kernels return `DISCONNECT=0`; the following null-name send returns to kernel
port 0 and produces the next SEQNUM (`1017` reference / `91` Rust after the
ordinary sequence), with matching normalized payload shape.

## Candidate and checks

- Build job `1dfb8d04ca1a` exited 0. `build.log` and `build-record.json` record
  image `4e04cdeb0602a63ed81c30de30d8f3e04ed7a437d5c5b350a687b468540801bc`.
  `verify.log` records a successful `xtask verify` for that image.
- Focused `net-core` `userspace_uevent` tests pass 23/23 in debug and release,
  including autobind, saved destination lookup, disconnect reset, and connected
  peer mismatch/allowed-peer behavior. `kernel-syscall` tests pass 7/7 in both
  profiles. Clippy and changed-crate rustfmt checks pass.
- The null-name live differential is `DIFF-PASS`: `CONNECT=0`, raw 49-byte
  payload equality, and no SEQNUM. The connected-peer differential is also
  `DIFF-PASS`: C is rejected with `-111`, B is allowed, and the raw payload
  matches. `comparison.txt`, `peer-comparison.txt`, and their raw logs are
  included.
- The disconnect differential is `DIFF-PASS`: `DISCONNECT=0`,
  `DISCONNECTED_SEND=49`, and the expected sequence increment and normalized
  payload shape on both sides.
- Workspace job `db292407d131` exited 0. The original `RUN-connect.log.gz` has
  392 result groups: **2,346 passed, 0 failed, 0 ignored**, and `Exit 0`. Its
  header records base `f1d094d48bc6ad0168522413bc11678af96fb656`, the required
  Linux pin, and the five staged Rust inputs. `workspace-job.log` preserves the
  wrapper result.
- Matrix job `6e200fd9152b` exited 0: **20/20 DIFF-PASS**, with eight boots and
  one attempt per boot. `matrix-job.log` and `matrix-logs.tar.gz` preserve the
  result, raw serial logs and metadata; their kernel hash is the image above.

## Reproduction

```sh
cargo run --locked -p xtask -- build --milestone netlink-connect-20261231 --record /tmp/opencode/netlink-connect-build-record.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 compare_connect.py reference.log rust.log
python3 compare_disconnect.py reference.log rust.log
python3 compare_peer.py peer-reference.log peer-rust.log
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-connect-20261231
```

Decompress the `.log.gz` artifacts before running the comparison scripts. The
probe sources are static `x86_64-unknown-none` inits linked with
`-C link-arg=-Ttext=0x200000`.

## Remaining gates

This unit covers connected destination state and peer checks within the
bounded inline queue. Larger user datagrams, other group masks, generalized
autobind collision fallback, general socket families/options, blocking waits,
full skb allocation and congestion, arbitrary-size ACK storage, listener
RCU/teardown, sysfs show/store and synthetic events, and the other SMP/RCU/IRQ/
online/type-2 gates remain open. The passing live checks do not establish
general destination or SMP parity.
