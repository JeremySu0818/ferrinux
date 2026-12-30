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

## IDA retry and per-HID lifetime

At 4d350d7d, cargo test --locked -p acpi-parse --test ida with the added
cases showed IdAlloc(-12) on a single bitmap miss and a second free still
finding the deleted HID. The pin retries from min after a fresh allocation
(lib/idr.c:466-473). The terminal failure test now fails both attempts.
The bounded pool cannot implement Linux reclaim or GFP policy. The sparse
case also fails node publication and checks that the reservation returns.
The IDA no longer exposes a writable XArray head. The pool stride uses a
transparent wrapper and address calculation creates no mutable borrow.

The cleanup test reuses the released slot before draining detached nodes.
The release callback touches only its own node after xa_node_free clears
the owner. This proves serialized host behavior. The payload allocates
through HidCounters but general live removal and concurrent RCU stay open.

Image 95ba71fc passed verify and 20/20 Q35 checks (532aac9168a6, no retries).
RUN-ida.log.gz has 2,302 passes including the compile-fail test. Release
tests for idr, drivers-base and acpi-parse passed 301 cases. Both new
507-operation Rust runs matched the previously recorded pinned
ida-xarray-20261230/differential-c.out byte for byte. The stream covers
ordinary mixed operations. Fault injection is Rust-only. See ida-results.tar.gz
for logs, driver, receipts and matrix. Clippy and changed-file rustfmt
passed. Crate-wide fmt reported 48 files byte-identical to the parent,
outside this patch. An intermediate callback test used an overlong HID
and returned DevIdsLimit. The corrected test uses short keys.

## Recovered workspace evidence

The initial checkout had 244 untracked files. The archives retain
repository-relative names, modes and original bytes. All members were
compared against the loose files before relocation. No ignore rule changed.
Historical logs may refer to the archived dist paths.

| Archive | Members | SHA-256 |
| --- | ---: | --- |
| build-records.tar.gz | 146 | f24467730b4fd47794c9922dfd40206cf426861f2a6b8cd4ab5c7f7c148a6cc9 |
| prior-attempts.tar.gz | 98 | 013e577ade9dc2ae76cb502a32eb94db4b85f5ef23fd0ec13c7ec7fc56ceacb0 |

The second archive includes 89 ACPI attempts, three hotplug recovery files
and six earlier IDA artifacts. Retain failures and superseded attempts as
history only. Inspect a file with `tar -xOf ARCHIVE REPOSITORY_PATH`.

Across the original range and these loose files, 657 JSON files parsed
and 288 gzip streams decompressed. These checks establish readability only.
All 85 per-commit Rust diffs were screened for changes to unsafe operations
and removed assertions or error paths. 52 commits touched Rust. The scan
does not establish correctness. Prioritize d73a9fca, f6a58168 and 96fc6b4e
for remaining callback, PIC and device access review.

Additional source checks covered the early command line NUL boundary
(cmdline_copy strips it before NextArg), default MPC IRQ exclusions and
type 5 ELCR short-circuit order. Type 2 still lacks an IRQ0 cfg. The pin
reads cfg->vector at io_apic.c:2086, while f7b_check_timer stops with
timer-no-cfg. Keep the external fault discrepancy open. The SLUB delivery
claim flags and unwind guard still need a full concurrent caller review.
