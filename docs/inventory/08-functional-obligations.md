# Functional obligations

Start with the [dependency register](dependency-tracking.md) and
[current foundation gaps](foundations.md). For a subsystem locate
its row below, then compare the cited source and Rust consumers. Register new
dependencies there and link detailed findings here. Preserve historical records.
Use descriptive filenames for additions. Digit-prefixed files in obligations/
are the immutable archive through 2088.

## Earlier audit and outstanding work by subsystem

These are verbatim segments of inventory 08 at f4cd4a9, indexed by original
lines. Status words, sequencing and task prompts inside are historical.
F/P/A there describe implementation depth. A means announcement only.
The later [recurrence audit](09-recurrence-audit-f24-f27.md) corrects
F.24–27 claims. Check [integration notes](10-integration-classification.md)
separately. A matching message alone never closes an obligation.

- [mb-verdicts](obligations/0001-mb-verdicts.md) · 1–63
- [f01-02-memory-printk](obligations/0064-f01-02-memory-printk.md) · 64–108
- [f03ab-pages](obligations/0109-f03ab-pages.md) · 109–203
- [f03c-sparsemem](obligations/0204-f03c-sparsemem.md) · 204–266
- [f03de-page-consumers](obligations/0267-f03de-page-consumers.md) · 267–382
- [f04-05-buddy-slub-initcalls](obligations/0383-f04-05-buddy-slub-initcalls.md) · 383–437
- [f06ab-clock](obligations/0438-f06ab-clock.md) · 438–528
- [f06cd-timekeeping](obligations/0529-f06cd-timekeeping.md) · 529–626
- [f07ab-interrupts](obligations/0627-f07ab-interrupts.md) · 627–720
- [f07c-clockevents](obligations/0721-f07c-clockevents.md) · 721–770
- [f08-devices](obligations/0771-f08-devices.md) · 771–823
- [kobject-links](obligations/live-kobject-links.md) · bounded parent/target and link-name handling verified on image `00220dc5…` (workspace job `2d7d127d3d5c`, 2,367 tests; matrix job `4546b4077d19`, 20/20); general sysfs/VFS and arbitrary-length kernfs name storage remain open
- [f09-resources-pci](obligations/0824-f09-resources-pci.md) · 824–940
- [f10ab-acpi-scan](obligations/0941-f10ab-acpi-scan.md) · 941–1012
- [f10c-resources](obligations/1013-f10c-resources.md) · 1013–1066
- [f13-acpi-runtime](obligations/1067-f13-acpi-runtime.md) · 1067–1153
- [f14-rtc](obligations/1154-f14-rtc.md) · 1154–1205
- [f15-acpi-tables](obligations/1206-f15-acpi-tables.md) · 1206–1271
- [f16-boot-features](obligations/1272-f16-boot-features.md) · 1272–1350
- [f16d-pm-pci-memory](obligations/1351-f16d-pm-pci-memory.md) · 1351–1419
- [f17-percpu-accounting](obligations/1420-f17-percpu-accounting.md) · 1420–1469
- [f18-perf-signals](obligations/1470-f18-perf-signals.md) · 1470–1542
- [f19-feature-bits](obligations/1543-f19-feature-bits.md) · 1543–1593
- [f20-swiotlb](obligations/1594-f20-swiotlb.md) · 1594–1621
- [f21-smp](obligations/1622-f21-smp.md) · 1622–1700
- [f22-23-mtrr-loop](obligations/1701-f22-23-mtrr-loop.md) · 1701–1736
- [f24-pci-drivers](obligations/1737-f24-pci-drivers.md) · 1737–1778
- [f25-drivers-net](obligations/1779-f25-drivers-net.md) · 1779–1835
- [piix-pata](obligations/live-piix-pata.md) · bounded disabled-i440FX PATA/ATAPI, legacy e1000, IRQ, and i801 paths; unsupported variants and failure/async/full-driver gates remain open
- [f26-tail](obligations/1836-f26-tail.md) · 1836–1883
- [f11ab-serial](obligations/1884-f11ab-serial.md) · 1884–1943
- [f11c-input](obligations/1944-f11c-input.md) · 1944–1992
- [fvt-console](obligations/1993-fvt-console.md) · 1993–2013
- [f12-block-net](obligations/2014-f12-block-net.md) · 2014–2087
- [cross-cutting](obligations/2088-cross-cutting.md) · 2088–2127
- [irq-row-out-of-slice](obligations/live-2089-irq-row-out-of-slice.md) · new at M-B.37 (batched kvfree_call_rcu subsystem; real irq_work machinery; WARN_ONCE announcement)
- [flush-mem-offline-witness-gap](obligations/live-2090-flush-mem-offline-witness-gap.md) · paired sheafless partials now distinguish skipped shrink
- [sheaf-prefill-representation](obligations/live-2091-sheaf-prefill-representation.md) · oversize storage, pfmemalloc state, barn-prefix ownership, and Maple Tree cleanup remain open
- [main-batch-post-commit](obligations/live-2092-main-batch-post-commit.md) · post-commit partial-free ownership, retry, and lock restoration remain open
- [shared-lock](obligations/live-shared-lock.md) · SharedSlub CAS lock repair is partially verified; real SMP/IRQ gates remain open
- [hot-add-device-check](obligations/live-hotadd-device-check.md) · bounded event-1 device-check and topology failure handling verified; device-core offline/online, F21 mask ordering, and the bounded ACPI enable-fail lineage are partially verified on images `b200c5ad…`, `5acd5c0e…`, and `b1179b49…`; disabled i440FX PCI is verified through final quirks on image `3ab31d87…`, while successful hot-add, level-6 disabled button/serial, full RCU/uevent and other SMP gates remain open
- [acpi-notify-admission](obligations/live-acpi-notify-admission.md) · ACPICA handler-list selection, deferred `acpi_bus_notify` device admission, CPU object publication, and completed-event gates are partially verified on image `58250b01…`; uncontrolled early timing, workqueue interleaving, RCU/uevent/online, and other SMP gates remain open
- [slub-rcu-offline-bridge](obligations/live-slub-rcu-offline-bridge.md) · GP and SLUB per-CPU callback queues now migrate through the live offline owner with retry-safe barrier and error handling, verified on image `21ac9765…`; full RCU/IRQ/uevent and other SMP gates remain open
- [uevent-netlink](obligations/live-uevent-netlink.md) · raw kobject environments, platform/single-HID MODALIAS, NETLINK_KOBJECT_UEVENT group-1 queues and the fourth postcore initcall remain partially verified on image `ed25dcae…` (workspace 2,275; matrix `08788e927025` 20/20). The current AMD family-0x0f x86_capability candidate passes 2,286 tests and six final-image production callback comparisons on image `81eb4fac…`, with final Q35 matrix `7a43df6fd1d3` 20/20; the bounded userspace uevent netlink subset additionally passes 2,292 tests, image verification and matrix `6f132f4475bf` 20/20 on image `e9b2d995…` (evidence `docs/evidence/smp-locking/netlink-uevent-20261230/`); the owned large-datagram candidate `2c624772…` passes verify, workspace job `059ba5188b8e` (2,359 tests), the exact 4,096-byte DIFF-PASS, and matrix job `c69009b5ee06` (20/20) (evidence `docs/evidence/smp-locking/netlink-large-20261231/`); the `SO_ERROR` candidate `98483bb2…` passes verify, final workspace job `69e7e6f55ce5` (2,360 tests), the normalized DIFF-PASS, and matrix job `bffc70f3cc82` (20/20) (evidence `docs/evidence/smp-locking/netlink-so-error-20261231/`); the socket identity candidate `ee387f96…` passes verify, workspace job `c4aaee39248e` (2,361 tests), the combined normalized DIFF-PASS, and matrix job `ec56035ba1ea` (20/20) (evidence `docs/evidence/smp-locking/netlink-socket-identity-20261231/`); the `SO_OOBINLINE` candidate `a148343b…` passes verify, workspace job `013cebb067ba` (2,362 tests), the combined normalized DIFF-PASS, and matrix job `195211bff77d` (20/20) (evidence `docs/evidence/smp-locking/netlink-oob-20261231/`); the reuse-option candidate `e9a1bcbf…` passes verify, workspace job `cecec6e0a600` (2,364 tests), the combined normalized DIFF-PASS, and matrix job `fff59ded782b` (20/20) (evidence `docs/evidence/smp-locking/netlink-reuse-20261231/`); the `SO_LINGER` candidate `8d2d772f…` passes verify, workspace job `31d2e6876cd6` (2,365 tests), the complete normalized DIFF-PASS at 3,384 bytes per side, and matrix job `742887b264d2` (20/20) (evidence `docs/evidence/smp-locking/netlink-linger-20261231/`); the boolean-flags candidate `5dee9e12…` passes verify, workspace job `6e02d516a637` (2,368 tests), the complete normalized DIFF-PASS at 4,578 bytes per side, and matrix job `5d102f025210` (20/20) (evidence `docs/evidence/smp-locking/netlink-flags-20261231/`); the low-water-mark candidate `8b11561b…` passes verify, workspace job `a539dc2b28cd` (2,369 tests), the complete normalized DIFF-PASS at 5,413 bytes per side, and matrix job `212266cf25e7` (20/20) (evidence `docs/evidence/smp-locking/netlink-lowat-20261231/`); the misc-flags candidate `bfa97c4e…` passes verify, workspace job `a97f19b050c5` (2,370 tests), the complete normalized DIFF-PASS at 6,583 bytes per side, and matrix job `26bcea1521e5` (20/20) (evidence `docs/evidence/smp-locking/netlink-misc-20261231/`); the BSD-compatibility candidate `4cb3ab42e…` passes verify, fresh workspace job `c8f9f6e4c499` (2,371 tests), the complete normalized DIFF-PASS at 7,444 bytes per side, and corrected matrix job `83f4d0b70d31` (20/20) (evidence `docs/evidence/smp-locking/netlink-bsdcompat-20261231/`); the send-buffer candidate `34318890…` passes verify, workspace job `19db0c771fe4` (2,372 tests), the complete normalized DIFF-PASS at 8,661 bytes per side, and matrix job `0de21b121ea6` (20/20) (evidence `docs/evidence/smp-locking/netlink-sndbuf-20261231/`); the peek-offset candidate `1bd6a53d…` passes verify, workspace job `d4a607dd6e04` (2,373 tests), the complete normalized DIFF-PASS at 9,208 bytes per side, and matrix job `e5544969a4a4` (20/20) (evidence `docs/evidence/smp-locking/netlink-peekoff-20261231/`); the accept-connection candidate `da9837e9…` passes verify, workspace job `6a35b8822854` (2,374 tests), the complete normalized DIFF-PASS at 9,555 bytes per side, and matrix job `2896e210b31c` (20/20) (evidence `docs/evidence/smp-locking/netlink-acceptconn-20261231/`); the SCM candidate `4eec840a…` passes verify, workspace job `772fca25463f` (2,375 tests), the complete normalized DIFF-PASS at 10,575 bytes per side, and matrix job `11f772e37c5c` (20/20) (evidence `docs/evidence/smp-locking/netlink-scm-20261231/`); the pacing candidate `a569237f…` passes verify, workspace job `553a8da3ff73` (2,376 tests), the complete normalized DIFF-PASS at 11,728 bytes per side, and matrix job `7c10e20a2ad8` (20/20) (evidence `docs/evidence/smp-locking/netlink-pacing-20261231/`); the NETLINK_LIST_MEMBERSHIPS candidate `60712cfb…` passes verify, workspace job `b7c764bf7265` (2,378 tests), and the complete live DIFF-PASS at 794 bytes per side, and matrix job `a66b159e2fa0` (20/20) (evidence `docs/evidence/smp-locking/netlink-list-20261231/`); the NETLINK_CAP_ACK candidate `dac90fee…` passes verify, workspace job `2842cb2b5763` (2,380 tests), and the complete live DIFF-PASS at 811 bytes per side, and matrix job `4e84855d8fe0` (20/20) (evidence `docs/evidence/smp-locking/netlink-cap-ack-20261231/`); the bounded NETLINK_EXT_ACK candidate `ab13d11c…` passes verify, workspace job `8d10d3495ad8` (2,382 tests), and the complete four-scenario DIFF-PASS at 1,517 bytes per side, and matrix job `c6f42b59dc15` (20/20) (evidence `docs/evidence/smp-locking/netlink-ext-ack-20261231/`); other vendor/family, auxiliary and multi-ID ACPI/OF MODALIAS, large-allocation fallback/allocation-failure injection and randomized autobind CRNG parity, general socket families/options/blocking waits and sysfs, heterogeneous AP, RCU/IRQ/online and other SMP gates remain open
- [pci-uevent](obligations/live-pci-uevent.md) · normal-header subsystem IDs and PCI class/ID/subsystem/slot/MODALIAS variables are partially verified on image `d56f5c5d…` (workspace 2,277; matrix `f50842f1d6ce` 20/20); bridge/CardBus/IOV, CPU/auxiliary and multi-ID ACPI/OF MODALIAS, general socket/sysfs and full RCU/IRQ/online gates remain open
- [initrd-scan](obligations/live-initrd-scan.md) · copied-table override consumption and physical installation verified by custom differentials; malformed/out-of-model edges, production RCU, and other SMP gates remain open
- [mpparse](obligations/live-mpparse.md) · floating-pointer scanning, early/late MPS/UP integration, PIC SCI/resource/legacy-IRQ handling, `_PRT` evaluation, dynamic IRQ/MSI allocation, corrected link wire formats, persistent penalties, mutable namespace integers, and ordered PIC diagnostics are partially implemented; the late-MPC/no-IO-APIC candidate passed workspace job `2c0138d6fc7c` (2,232 tests) and normal matrix job `f6a86c918480` (20/20). Repeated warning state, the late-MPC unknown-entry dump, tested default/no-IRQ MPC paths, and the tested 40-byte short declared MPC extent are partially implemented (workspace logs 2,242 and 2,244 tests; matrices `b0ce23ba22df` and `a74111bb86d9` passed 20/20), but full warning stack/register dumps, the type-2 raw-NULL-dereference mismatch, remaining malformed MPC/header and other UP fallback paths, hot-add/RCU/uevent, full MSI/proc verification, and other SMP gates remain open; evidence is in `docs/evidence/smp-locking/mpc-default-20261230/`, `docs/evidence/smp-locking/mpc-short-20261230/`, `docs/evidence/smp-locking/type2-cfg-20261230/`, `docs/evidence/smp-locking/mpc-extents-20261230/`, `docs/evidence/smp-locking/mpc-up-fallback-20261230/`, and `docs/evidence/smp-locking/no-mps-no-madt-20261230/`.
- [ida-xarray](obligations/live-ida-xarray.md) · XArray-backed IDA and ACPI per-HID allocation verified in the host model; production RCU production, full allocation domain, and per-HID lifetime remain open
- [pdc-vendor](obligations/live-pdc.md) · Intel/Centaur vendor gating and raw capability-bit regressions are implemented; idle execution, namespace walk, full feature-word/Xen handling, and production RCU remain open
- [idle-override](obligations/live-idle-override.md) · exact early `idle=` parsing/state and `_PDC`/`_CST` consumers are implemented; idle-routine selection, scheduler poll behavior, and broader SMP gates remain open
- [next-arg](obligations/live-next-arg.md) · pinned `next_arg` quoting and `parameq` normalization are implemented and integrated into the early idle/APIC pass; other early consumers and broader SMP gates remain open
- [early-options](obligations/live-early-options.md) · shared first-match/delimiter parsing and early `iommu`/`swiotlb` handlers are implemented; the B-39-1 iommu gate, idle execution, and broader SMP gates remain open
- [pool-release](obligations/live-pool-release.md) · direct pool release, outstanding objects, stale slots, and failure-atomic teardown remain open
- [krealloc-copy](obligations/live-krealloc-copy.md) · replacement cleanup after a model copy failure and old-object free failures remain open
- [vma-split](obligations/live-vma-split.md) · backed VMA split rollback, temporary-object cleanup, and failure atomicity remain open
