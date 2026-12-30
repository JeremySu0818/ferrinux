# Review of 6b737a8e..3dceac08

The range inventory covers 85 commits and 4,146 paths (69 kernel, 55 validation,
11 build, 19 contracts, four guidance and 3,988 evidence). This is a partial
review. Remaining work includes intermediate patches and the full call chains
for SLUB/RCU, hotplug, AML, initrd, MPS/PIC, CPU capabilities, early options,
PCI, ATA and other devices. Historical evidence does not verify those paths
on this candidate.

## Netlink and init memory

Before repair four host regressions failed (before.log.gz). The pin calls
uevent_net_broadcast on the remaining skb before netlink_rcv_skb pulls each
aligned record. With a one-digit sequence, 2,023 data bytes fit exactly,
2,024 consume the sequence and generate a unicast EINVAL reply. Exercise
also covers success ACK bytes, listener isolation, peek and truncation,
overrun, error priority and fd reuse. The bounded FIFO owns inline copies,
not Linux skb references. Full queue congestion, arbitrary size ACKs, general
SCM, CAP_SYS_ADMIN checks outside root init, randomized autobind, multiple
iovecs, scheduling, partial fault copies and live SMP serialization remain open.

The x86 sink snapshots unaligned records, checks each transfer against the
two RW user PMDs installed by run_init and writes results in syscall order.
This assumes a stopped single user task and disjoint kernel storage. Host
tests cover PMD ends and arithmetic overflow. General page walks, arbitrary
ELF layouts and fault recovery remain unverified. The synchronous test
release count is now thread local after a parallel failure in the prior
netlink-uevent-20261230/workspace-failed.log.

Image 0e44aaa2 passed xtask verify and matrix ccee62d34170 (20/20, eight
first attempts). RUN.log.gz has 2,298 passes and no failures or ignored tests.
Focused debug and release tests passed 55 each. Formatting and Clippy passed
with the same 35 payload warning headings as the preceding evidence.

Build probe.rs.gz with the tests/initramfs recipe and extra rustc flag
-C link-arg=-Ttext=0x200000. Jobs 2f148986f5e1 and 7ffb66262d59 used the
same init.cpio.gz. Both serial logs show PEEK=3 FLAGS=32 NAMELEN=12 FAMILY=16,
then two intact messages and FINAL_FLAGS=0 EMPTY=-11. The prior compare.py
checks both payloads after normalizing only the absolute SEQNUM. Linux had
1015/1016 and Rust 89/90, hence different byte counts. The new probe checks
the syscall result directly. ACK coverage remains host only.
