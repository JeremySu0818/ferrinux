# Scattered userspace uevent sendmsg — 2026-12-31

Status: **partial implementation with live differential, workspace and Q35
matrix evidence; not a general socket/sysfs or SMP completion claim**. The
active `smp` obligation remains `recheck`.

## Source-derived contract

The pinned send path is `net/socket.c:2590-2653` (`__copy_msghdr` and
`copy_msghdr_from_user`) followed by `net/netlink/af_netlink.c:1848-1935`
(`netlink_sendmsg`). `__copy_msghdr` rejects `msg_iovlen > UIO_MAXIOV` with
`EMSGSIZE` before `import_iovec`; `lib/iov_iter.c:1276-1415` then imports all
iovec records, checks signed lengths before address ranges, validates each
source extent, and applies `MAX_RW_COUNT`. The complete message is copied to an
skb before `uevent_net_rcv_skb` runs. `lib/kobject_uevent.c:699-770` increments
`SEQNUM`, checks the remaining skb length before expanding/copying it, appends
the sequence suffix, and removes the netlink header.

`netlink_sendmsg` also checks `len > sk_sndbuf - 32` after autobind and before
skb allocation (`af_netlink.c:1891-1905`). The pinned x86_64 default is
`sysctl_wmem_default = SK_WMEM_DEFAULT = 212992` (`net/core/sock.c:289,3760-3770`
and `include/net/sock.h:3082-3090`); a reference-only getsockopt probe recorded
`SNDBUF_RC=0 SNDBUF=212992` in `reference-sndbuf.log.gz`.

The Rust implementation adds `ImportedSendMessage` at the init syscall
boundary, a safe `MessageSource` interface in `net-core`, and
`NetlinkSockets::user_sendmsg_scattered`. The adapter validates the complete
iovec array and every source extent before autobind, sequence, broadcast, or
ACK state changes. Net-core reads headers and bounded callback/ACK extents
across segment boundaries without receiving user pointers. It applies the
same default send-buffer limit after autobind. The existing contiguous
`user_sendmsg` path delegates to the same operation.

## Counterexamples and repairs

The first scratch probe split one netlink header after byte 7 and used two
iovecs. Before the repair, pinned Linux returned `SEND=49`, `SEND2=49`, and
received both messages; the Rust image returned `SEND=-95`, `SEND2=-95`, and
`RECV=-11`/`RECV2=-11`. The original logs are preserved in
`superseded/reference-before.log.gz` and `superseded/rust-before.log.gz`.

The enhanced probe checks an excessive count, a negative-length and
invalid-address combination, an invalid multi-iovec address, and a zero-iovec
request. Both sides return `BAD_COUNT=-90`, `BAD_LEN=-22`, `BAD_ADDR=-14`, and
`ZERO=-61`. The first candidate incorrectly returned `EINVAL` for the
excessive count; `superseded/*ems-gsize-mismatch.log.gz` preserves that failed
comparison. The pinned `__copy_msghdr` early `EMSGSIZE` check is now used.

A second adversarial probe used a 212,961-byte scattered request. Before the
send-buffer repair, pinned Linux returned `LARGE=-90` while Rust returned
`LARGE=212961`; those logs are in `superseded/reference-large-before.log.gz`
and `superseded/rust-large-before.log.gz`. The final probe checks both sides
of the limit: `LARGE_ALLOWED=212960` and `LARGE=-90` match.

## Candidate and checks

- Build job `72abecd73cd6` exited 0. `build.log` and `build-record.json` record
  image `a2bce43fb04dd2a227d6b4c636e409fac177859467b19e85f5611fae8e280a62`.
  `verify.log` records a successful `xtask verify` for that image.
- Workspace job `a167d66d4f64` exited 0. The original `RUN-sndbuf.log.gz` has
  392 result groups: **2,337 passed, 0 failed, 0 ignored**, and `Exit 0`. Its
  header records base `afc7defe133a14c4c2aa04cc6a88a64fc88ad02b`, the required
  Linux pin, and the five staged Rust inputs. `workspace-job.log` preserves the
  job wrapper result.
- Focused `net-core` `userspace_uevent` tests pass in debug and release: 15/15
  each. Coverage includes every two-segment split of a two-record packet, a
  split header/payload control, validation before side effects, a large
  remaining-skb error ACK gathered across segments, and the send-buffer limit
  after autobind. `net-core` and `kobject` Clippy and changed-crate rustfmt
  checks pass.
- The live Q35 differential uses the same initramfs
  (`5c95250cfd78441559648076f493e964efb3e988b72be415ca1decb4349bfa67`) and
  QEMU 11.1.4, qemu64, 2048 MiB, four CPUs, and
  `console=ttyS0 panic=-1 nokaslr`. `reference.log.gz` and `rust.log.gz` are the
  byte-preserved serial logs. `comparison.txt` is `DIFF-PASS`: both normalized
  payloads match, each sequence increases by one, all importer controls match,
  and both send-buffer threshold results match. Only the absolute SEQNUM offset
  is normalized; the reference sequence is 1015/1016 and Rust is 89/90.
- Matrix job `2b64e08d27d3` exited 0: **20/20 DIFF-PASS**, with eight boots and
  one attempt per boot. `matrix-job.log`, `matrix/attempts.txt`, all comparison
  files, raw serial logs and metadata are preserved in `matrix-logs.tar.gz`
  (including `matrix/attempts.txt`); their kernel hash is the image above.
- Earlier build attempts, the failed EMSGSIZE comparison, the pre-send-buffer
  workspace/matrix, and the large-message counterexample are retained under
  `superseded/`; they are not final evidence.

## Reproduction

```sh
cargo run --locked -p xtask -- build --milestone netlink-scatter-sndbuf-20261231 --record /tmp/opencode/netlink-scatter-sndbuf-build-record.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 tools/tests/context.py --exercise docs/evidence/smp-locking/netlink-scatter-20261231/RUN-sndbuf.log.gz
gzip -dc reference.log.gz > /tmp/opencode/netlink-reference.log
gzip -dc rust.log.gz > /tmp/opencode/netlink-rust.log
python3 compare.py /tmp/opencode/netlink-reference.log /tmp/opencode/netlink-rust.log
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-scatter-sndbuf-20261231
```

The probe is built as a static `x86_64-unknown-none` init with
`-C link-arg=-Ttext=0x200000`, packed as `probe-initramfs.cpio.gz`, and booted
with the pinned reference kernel and candidate image under the conditions
above. The comparison script normalizes only the decimal SEQNUM field.

## Remaining gates

This unit covers scattered **send** requests to kernel port 0 in the existing
bounded uevent path with the default send-buffer limit. Scattered receive
buffers, connected and multicast destinations, general socket families and
socket options, blocking waits, full skb allocation and congestion, arbitrary-
size ACK storage, general user copy faults, listener RCU/teardown, sysfs
show/store and synthetic events, and the other SMP/RCU/IRQ/online/type-2 gates
remain open. The passing matrix establishes only the recorded boot comparisons,
not general socket/sysfs or SMP parity.
