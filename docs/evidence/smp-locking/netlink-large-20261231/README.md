# Netlink owned large datagrams — 2026-12-31

Status: **bounded owned large-datagram storage implemented with live, workspace,
and Q35 matrix evidence**. This does not claim general socket/sysfs, randomized
CRNG, allocation-failure/vmalloc fallback, listener-RCU, or SMP parity. The
active `smp` obligation remains `recheck`.

## Counterexample and pinned contract

Pinned `netlink_sendmsg` allocates an skb with `netlink_alloc_large_skb`, copies
the complete message before broadcast/unicast, and gives queued clones their
own skb lifetime. The previous Rust `UeventMessage` instead owned only
`[u8; UEVENT_MESSAGE_SIZE]`; explicit unicast and multicast returned `ENOMEM`
above that boundary before destination lookup.

The discriminating input is a 4,096-byte explicit unicast from port 200 to
port 100. The preserved pre-change runs used the same initramfs and Q35
conditions:

- reference: `LARGE_SEND=4096`, `LARGE_RECV=4096`, source PID 200, and exact
  payload match;
- Rust image `87c0f74ff2434485570f83f15f5945bb33edc4b9eb4601ea45e2965b123d07aa`:
  `LARGE_SEND=-12`, `LARGE_RECV=-11`, and no delivered payload.

Raw logs and metadata are in `before/`; the probe source and initramfs are beside
this file. The repaired transition allocates/copies before delivery, and clones
retain the bytes until their final owner drops.

## Implementation owner

`InitSyscallSink` in `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` routes the
syscall to `NetlinkSockets`. `UeventMessage` retains inline storage for small
messages and uses `owned.rs` for fallible, reference-counted large storage.
The payload global allocator uses the existing live buddy/SLUB owners and is
published only after the postcore uevent initializer makes them usable.
Send parsing and ACK copies use the same owned image, so a user copy fault is
reported before multicast, unicast, callback, sequence, or ACK side effects.

## Verification state

- Build job `93da67eec2cc` exited 0. `build.log` and `build-record.json` record
  image `2c6247725ba0281e0d56a57c70d7c75c3af12fe1d5d444d240279c72f8aad33f`;
  `verify.log.gz` records successful `xtask verify`.
- Focused net-core `userspace_uevent` tests pass **36/36** in debug and release,
  including large unicast/multicast, peek, and clone lifetime. Kernel-syscall
  tests pass **7/7** in both profiles. Touched-crate rustfmt and Clippy checks
  pass; payload diagnostics remain at the existing baseline.
- Workspace job `059ba5188b8e` exited 0. `RUN-workspace-2.log.gz` contains 392
  result groups: **2,359 passed, 0 failed, 0 ignored**, and `Exit 0`. Its header
  matches HEAD, the Linux pin, and all six staged Rust inputs. The earlier
  setup-only failure `906a79edfbe2` is preserved separately and ran no tests.
- The complete 4,096-byte differential is `DIFF-PASS`: send/receive lengths,
  source address, first/last bytes, and exact payload match. `comparison.txt`
  and the raw logs are included.
- Matrix job `c69009b5ee06` exited 0: **20/20 DIFF-PASS**, with one attempt per
  boot. All eight raw logs reached the completion sentinel without a model
  panic; every metadata file names the image above. `matrix-job.log`,
  `matrix-attempts.txt`, and `matrix-logs.tar.gz` preserve the results.

## Remaining gates

This unit covers owned storage through the bounded netlink send/receive path,
not every Linux skb allocation leg. Allocation-failure injection, vmalloc
fallback, full skb truesize/congestion behavior, listener RCU/teardown,
randomized autobind CRNG parity, general socket families/options/sysfs, and the
other RCU/IRQ/online/SMP gates remain open. The fixed-Q35 boot matrix does not
establish heterogeneous-AP or general userspace netlink parity.

## Reproduction

```sh
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 docs/evidence/smp-locking/netlink-large-20261231/compare_large.py \
  docs/evidence/smp-locking/netlink-large-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-large-20261231/rust-after.log.gz
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-large-20261231
```
