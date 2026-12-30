# Scattered userspace uevent receivemsg — 2026-12-31

Status: **partial implementation with live differential, workspace and Q35
matrix evidence; not a general socket/sysfs or SMP completion claim**. The
active `smp` obligation remains `recheck`.

## Source-derived contract

The receive syscall imports its msghdr and iovec iterator before
`netlink_recvmsg` (`net/socket.c:2887-3009`, `lib/iov_iter.c:1276-1415`).
`net/netlink/af_netlink.c:1937-2022` then removes or peeks the datagram,
copies at most the iterator capacity, reports truncation, and frees a normal
received datagram. On x86-64, runtime-length `access_ok` checks the user limit
and overflow (`arch/x86/include/asm/uaccess_64.h:56-107`); `USER_PTR_MAX` is
`TASK_SIZE_MAX` (`arch/x86/kernel/cpu/common.c:2646-2654`). For the pinned
qemu64 configuration LA57 is clear, so the limit is
`0x00007ffffffff000` (`arch/x86/include/asm/page_64.h:138-149`). A mapped-page
fault is a separate, later event: a valid-but-unmapped destination can fail
after the datagram has been removed, while `MSG_PEEK` leaves it queued.

The Rust implementation shares `ImportedMessage` between send and receive.
Its metadata pass validates the iovec array, signed lengths, `access_ok`
extents and `MAX_RW_COUNT` truncation before queue effects. `MessageSource`
and `MessageSink` keep user pointers out of unsafe-free net-core;
`NetlinkSockets::user_recvmsg_into` performs the existing remove/peek transition
before the sink write. `arch-x86-mm::access_ok` implements the pinned runtime
range rule, while `init_user_range` remains the copy-time mapped-PMD check.

## Counterexamples and repairs

The first receive probe used two output iovecs split after byte 7. Before the
repair, pinned Linux returned `RECV=45` and `RECV2=45`; the previous Rust image
returned `RECV=-95` and `RECV2=-95`. The original logs are in
`superseded/reference-before.log.gz` and `superseded/rust-before.log.gz`.

A second probe queued two messages and supplied an overflowing first receive
iovec. Before the access-order repair, Linux rejected the import and retained
the first queued message (`1017` after the ordinary sequence), while Rust
removed it at the later mapped-page check and returned the second (`92` after
normalization). The failed comparison is preserved in
`superseded/comparison-overflow-before-access.txt` and
`superseded/rust-overflow-before-access.log.gz`. The final implementation
rejects the overflow during import, before queue removal.

A neighboring control uses address `1`, which is range-valid but unmapped.
Both kernels consume the first datagram on the copy fault and return the second
on retry. This control remains `DIFF-PASS`, proving that the access-order fix
did not suppress the pinned copy-fault behavior.

## Candidate and checks

- Build job `cae62a3b3ecc` exited 0. `build.log` and `build-record.json` record
  image `14180c09a859e4e547f20d35d8d93bc179a3c2cd668d8215c510283fbef39412`.
  `verify.log` records a successful `xtask verify` for that image.
- Workspace job `04e9fa62bc1a` exited 0. The original `RUN-access.log.gz` has
  392 result groups: **2,341 passed, 0 failed, 0 ignored**, and `Exit 0`. Its
  header records base `3ec769755c0f52543cd731e84ff9a1d7f4616e85`, the required
  Linux pin, and all six staged Rust inputs. `workspace-job.log` preserves the
  wrapper result.
- Focused `arch-x86-mm` tests pass 10/10, including user-limit and overflow
  boundaries. Focused `net-core` `userspace_uevent` tests pass 18/18 in debug
  and release, covering every output split, peek, write faults, truncation and
  zero capacity. Clippy and changed-crate rustfmt checks pass.
- The normal live Q35 differential uses the same initramfs
  (`f40eca389db97a2c298cdd36cfc3cbbf31be43a1300196bbe62ab7e625fd8e8b`) and
  QEMU 11.1.4, qemu64, 2048 MiB, four CPUs, and
  `console=ttyS0 panic=-1 nokaslr`. `reference.log.gz` and `rust.log.gz` are the
  byte-preserved serial logs; `comparison.txt` is `DIFF-PASS`. Only absolute
  SEQNUM values are normalized.
- `fault-overflow-comparison.txt` and `fault-copy-comparison.txt` are both
  `DIFF-PASS`. They verify queue identity as well as return codes: overflow
  retains the first queued message, while the valid-range copy fault consumes
  it. The corresponding probe sources, initramfs images and raw logs are
  included beside the comparisons.
- Matrix job `3ba714bf1de7` exited 0: **20/20 DIFF-PASS**, with eight boots and
  one attempt per boot. `matrix-job.log` and `matrix-logs.tar.gz` preserve the
  result, raw serial logs and metadata; their kernel hash is the image above.
- Earlier receive candidates and the failed overflow comparison are retained
  under `superseded/`; they are not final evidence.

## Reproduction

```sh
cargo run --locked -p xtask -- build --milestone netlink-recv-access-20261231 --record /tmp/opencode/netlink-recv-access-build-record.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 tools/tests/context.py --exercise docs/evidence/smp-locking/netlink-recv-20261231/RUN-access.log.gz
python3 compare.py reference.log rust.log
python3 compare_fault.py fault-overflow-reference.log fault-overflow-rust.log overflow
python3 compare_fault.py fault-copy-reference.log fault-copy-rust.log copy
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-recv-access-20261231
```

The comparison scripts expect decompressed serial logs; decompress the
`.log.gz` artifacts first. The probe sources are static `x86_64-unknown-none`
inits linked with `-C link-arg=-Ttext=0x200000`.

## Remaining gates

This unit covers scattered send and receive requests to kernel port 0 in the
existing bounded uevent path, including the pinned import/copy fault ordering
for the fixed qemu64 configuration. Connected and multicast destinations,
general socket families/options, blocking waits, full skb allocation and
congestion, arbitrary-size ACK storage, other CPU/LA57 address models, general
VMA behavior, listener RCU/teardown, sysfs show/store and synthetic events, and
the other SMP/RCU/IRQ/online/type-2 gates remain open. The passing matrix
establishes only the recorded boot comparisons, not general socket/sysfs or
SMP parity.
