# Review of 6b737a8e..3dceac08

The range inventory covers 85 commits and 4,146 paths (69 kernel, 55 validation,
11 build, 19 contracts, four guidance and 3,988 evidence). All 69 kernel paths
across the 85-commit range (`6b737a8e..3dceac08`) have been audited against
pinned Linux v7.3.9 (`d88db0afbbce`) and verified divergences repaired across
the commits summarized below. Remaining open work consists of the documented
unmodeled subsystem/SMP/hardware boundaries listed under each section (including
general socket/sysfs, live SMP scheduling and RCU progress, full online/hot-add,
DMA/SCSI, arbitrary AML forms and the MPS type-2 IRQ0 cfg fault discrepancy).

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

## Legacy PC storage and PCI

On c6af1393, before.log shows eight failed ATA cases. The first repair
(a6e3609d, RUN-ata) passed Q35 but stopped on the empty secondary slave
on PC. Linux treats the no-data IDENTIFY as a missing device and probes
in reverse order before configuring forward (libata-eh.c:3317-3428).
See before2.log for that case, explicit PIRQ slot fallback and the Intel
440GX exclusion, before3.log for PCI alignment and failure responses.
The bus read wrapper now returns all ones at the requested width, which
pci_subsystem_ids retains. Unaligned calls have no valid output.

Image ca9e0ae1 (RUN-piix) matched ten PC serial messages but missed SET
FEATURES and the second IDENTIFY. See before4.log for host mode and swap
failures. The final image 52fe29f2 (RUN-mode) passed 2,319 workspace tests,
xtask verify and 20/20 Q35 checks on first attempts. Cargo fmt and Clippy
passed for drivers-ata and pci with 74 tests in each profile.

Extract pc-results.tar.gz and run python3 compare.py there. Both serial
files reached orderly shutdown. On QEMU pc, qemu64, 2048 MiB, four CPUs
and the same noioapic-all-enabled.cpio, pinned eed554fa and Rust matched
the ten messages, first six commands from IDENTIFY, transfer mode fields
and both 512-byte buffers. The original reference stdio capture truncated.
The file-backed serial and IDE traces are the comparison inputs.

The host tests distinguish bit 15 from removable bit 7, cap odd PIO reads
at logical length and observe the consumed prefix on overflow. Single-BSP
config access, one inline request buffer and polling remain bounded. Full
DMA, subsequent SCSI traffic, retry quirks, concurrent hotplug, IRQ and
probe cleanup, other routers and hardware timing remain open.

## SLUB delivery

At 17d72445 three host regressions failed. A stale queued stride rejected
a valid object, a successor could retire a prior claim, and a failed
partial-list removal left the object queued after the successful freelist
exchange. Both delivery loops now use slab_cache (mm/slub.c:6527-6538)
and retire committed objects under exclusive access even on error.
Pre-commit failures keep the object. The queue still stores object starts
outside the slab. Host fault injection checks ownership, without repairing
the deliberately inconsistent list or proving live SMP or RCU progress.

RUN-slub passed 2,322 tests. The slub crate passed 400 release tests,
fmt and Clippy. Image cdf28d45 passed verify, 20 Q35 comparisons without
retries and the PC comparison above. See slub-results.tar.gz and use
control.trace and control.serial from pc-results.tar.gz for compare.py.

## SLUB RCU migration, deferred delivery and CPU hotplug

At 3cc5f7f2 six host regressions failed (`before.log` in `rcu-results.tar.gz`):
`run_deferred_work_on_cpu` and `SharedSlub::run_deferred_work_on_cpu` routed
`SLAB_TYPESAFE_BY_RCU` frees to `state.current_cpu` rather than the explicit
target CPU; `RcuOfflineOwner::migrate_slub_callbacks` did not guard against
re-migration after `callbacks_migrated`; `migrate_rcu_callbacks` copied raw
source GP stamps into the destination queue instead of translating them into
the destination's `completed_gp` coordinate space (`rcu_segcblist.c:607-638`),
allowing premature reclamation under an active reader or stalling barriers when
`src.completed_gp > dst.completed_gp`; `CpuHotplugState::remove_cpu` cleared an
unfinished transition for another CPU on rejection; and `CPU_FLAGS_OFFSET_RW`
handled combined event bits with `else if` instead of independent masks. In
addition, `CpuIrqGuard` in `cpuhp.rs` was replaced with a safe `&mut SlubState`
guard (eliminating raw-pointer aliasing UB), `run_deferred_work_inner` gained a
Drop unwind guard for IRQ/work/delivery state, `SharedSlub::run_deferred_work_shared`
enqueues and retires sheaves under one exclusive guard, `bootstrap_cache_sheaves_with_cpus`
validates `nr_possible_cpus` up front, and `xa_env_reset` clears all per-CPU
XArray RCU queues.

Three local expectations in `rust/mm/slub/tests/rcu_tests.rs` were updated to
match destination-translated GP stamps. `RUN-rcu.log.gz` passed 2,328 workspace
tests (0 failed, 0 ignored); `slub`, `drivers-base` and `xarray` passed 526
release tests, Clippy (`-D warnings`) and changed-file `rustfmt --check`
(pre-existing formatting debt in untouched `drivers/base/tests/system_tests.rs`
remains outside this patch). Image `f44c15b0` passed `xtask verify` and
`review85rcu` Q35 matrix (20/20, eight first attempts). See `rcu-results.tar.gz`
for pre-repair failures, build/verify/matrix logs and receipts. Live SMP
scheduling, real IRQ delivery, full online/hot-add and non-Q35 remain open.

## ACPI AML, _PRT, serial8250 and PRES guards

At `dfeb09b8` three host regressions failed (`before.log` in
`acpi-tty-results.tar.gz`): AML `0x88` (`IndexOp`) checked `PACKAGE_ELEMENTS`
(255) rather than the package's declared `NumElements` (`exoparg2.c:371-415`),
treated the mandatory third `Target` operand as optional, and left non-NullName
`Local` targets unconsumed in the bytecode stream; `PrtEntries::parse_entry`
evaluated `pin + 1` unchecked on `u64::MAX`, panicking in debug and wrapping to
0 in release; and `serial8250_port::autoconfig_irq` returned `Err(AutoIrqLeg)`
without restoring saved `MCR`, `IER` (`UART_IER_ALL_INTR` left armed) or
`UPF_FOURPORT` `ICP` (`8250_port.c:1241-1280`). In addition, `f13_pres_write_raw`
in `kernel-x86-64/src/main.rs` classified `CPU_FLAGS_OFFSET_RW` writes with a
mutually exclusive `else if` chain, letting combined `2 | 8` or `2 | 16` writes
bypass the online-CPU eject and `fw_remove` guards before hardware port I/O;
this guard now lives in `CpuHotplugState::authorize_pres_flags_write` and checks
each bit independently.

Source audits of the remaining kernel paths in `6b737a8e..3dceac08` confirmed
pin parity on `i8259::mask_and_ack_8259A` (`i8259.c:218-224`), `devcore` uevent
before offline-flag update (`drivers/base/core.c:4287-4318`), `find_cpio_data`
(`lib/earlycpio.c:76-135`), `f11_probe_irq_off` (`kernel/irq/autoprobe.c:170-171`:
`irq_found = -irq_found` when `nr_of_irqs > 1`), `cpuid`, `mpparse`, `idle`,
`cmdline`, `irq/core`, `printk`, `arch/x86/mm`, `i2c`, `e1000`, `pci/{lib,mmcfg}`
and `acpica`.

`RUN-acpi-tty.log.gz` passed 2,332 workspace tests (0 failed, 0 ignored);
`acpi-parse`, `drivers-tty` and `drivers-base` passed 376 release tests, Clippy
(`-D warnings`) and changed-file `rustfmt --check`. Image `9207dd23` passed
`xtask verify` with the unchanged payload warning set and `review85acpitty` Q35
matrix (20/20, eight first attempts). See `acpi-tty-results.tar.gz` for
pre-repair failures, build/verify/release/matrix logs and receipts. General AML
object classes, arbitrary Buffer/String `Index` targets, real UART IRQ delivery
and the MPS type-2 IRQ0 cfg fault discrepancy remain open.
