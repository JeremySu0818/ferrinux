# PCI uevent and MODALIAS

Status: partially addressed; the active `smp` obligation remains **recheck**.

The normal-header PCI probe now captures subsystem vendor/device IDs after
the BARs, preserves them on config-read errors, and attaches a `PciUeventData`
record after header fixups and immediately before `device_add`. The PCI bus
uevent callback emits the pinned class, ID, subsystem, slot-name and MODALIAS
variables through the live kobject/netlink path. Non-normal header types keep
the existing fail-loud geometry gate.

Image `d56f5c5d34cd…` passes `xtask verify`, a metadata-complete 2048 MiB
`DIFF-PASS`, workspace `RUN.log.gz` (2,277 tests), and Q35 matrix job
`f50842f1d6ce` (20/20). All 40 PCI host tests pass; normalized Clippy
diagnostics match the isolated HEAD baseline. Evidence:
`docs/evidence/smp-locking/pci-uevent-20261230/README.md` and its raw records.

Error-response follow-up: the bounded `pci_setup_device` header/class read-error
path is corrected on image `40d74d63…`. Premature `-EINVAL` returns are removed
so the pinned width-specific error response reaches the unknown-header `-EIO`
decision. A gdb-forced reference read returned `PCI_SETUP_RC=-5`; the Rust
regression changed from `Err(-22)` to `Err(-5)` with matching response fields.
Workspace job `b45e41f2b551` passed 2,484 tests, and final Q35 matrix job
`f47b229325b8` passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/pci-setup-error-20261231/`.

BAR-sizing follow-up: the bounded `__pci_size_bars` error path is corrected on
image `75f8060a…`. Read/write errors no longer skip mask/read/restore; the
wrapper's width-specific error response is preserved. A gdb-forced reference
BAR read returned `PCI_SETUP_RC=0` after the expected writes, and the Rust
regression changed the size from `0` to `0xffffffff`. Workspace job
`c411321a515b` passed 2,485 tests, and final Q35 matrix job `6c61cdb67d1e`
passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/pci-bar-sizing-error-20261231/`.

Command-decode follow-up: the bounded `pci_read_bases` `PCI_COMMAND` read-error
path is corrected on image `adc4d57a…`. The pinned gdb probe observed the
`0xfffc` decode-disable and `0xffff` restore writes with `PCI_SETUP_RC=0`; the
Rust regression observes the same writes and retains its pre-fix empty-write
failure. Workspace job `0740fb64db8d` passed 2,486 tests, and final Q35 matrix
job `6c3ab71b8a7a` passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/pci-command-error-20261231/`.

Capability-read follow-up: `find_cap` now preserves the pinned wrapper error
responses for status and capability-pointer reads. The pinned normal and
forced-status lookups both entered `__pci_find_next_cap`, and gdb `finish`
reported `PCI_FIND_CAP_RC=224` for both. The Rust regression covers the normal chain, status error, and pointer error
with results `0x40`, `0x40`, and `0xfc`. The pre-fix Rust results were `0x40`,
`0`, and `0`. Workspace job `45620a075eb8` passed 2,486 tests, and final Q35
matrix job `8f94a87791f3` passed 20/20 with one `flag4096` PIT retry; both
attempts are preserved. Evidence: `docs/evidence/smp-locking/pci-capability-error-20261231/`.

Video-fixup follow-up: `pci_fixup_video` now uses the wrapper's command error
response and performs the ROM read/modify/write after a ROM read error. The
combined pinned probe observed `PCI_ROM_WRITE value=0xfffffffe`; the Rust
regression observes the same write and shadow transition. Workspace job
`ef63321e3abf` passed 2,486 tests, and final Q35 matrix job `b33ff94ed313`
passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/pci-video-error-20261231/`.

Resource-allocation follow-up: `pcibios_allocate_dev_resources` now uses the
wrapper's command error response for pass selection and performs the pass-0 ROM
read/modify/write after a ROM read error. The pinned probe reached BAR 0's claim;
the Rust regression observes the same claim transition and ROM write. Workspace
job `8fe6ce9bb5f6` passed 2,486 tests, and final Q35 matrix job `08885810510c`
passed 20/20 with no retries. Evidence: `docs/evidence/smp-locking/pci-alloc-error-20261231/`.

Legacy IDE follow-up: `pci_legacy_ide_quirks` now ignores the `PCI_CLASS_PROG`
read result like the pinned path. A controlled class-injected reference probe
returned `PCI_SETUP_RC=0` with no legacy override messages; the Rust regression
observes four normal overrides and a successful no-op on the `0xff` error
response. Workspace job `c29070edc7c6` passed 2,486 tests, and final Q35 matrix
job `f15cf810493c` passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/pci-ide-error-20261231/`.

I/O region and layout follow-up: with `CONFIG_PCI_IOV` disabled, the Rust bridge
resource index is corrected from 13 to 7 and `NRES` from 17 to 11. The pinned
probe reached `pci_claim_resource` with `nr=7` after a forced region read error;
the Rust regression observes the normal `0x40..0x7f` and error `0xffc0..0xffff`
regions. Workspace job `7be440abbf4c` passed 2,487 tests, and final Q35 matrix
job `7eca743643ff` passed 20/20 with no retries. Evidence:
`docs/evidence/smp-locking/pci-quirk-error-20261231/`.

PIIX4 devres follow-up: `piix4_io_quirk` and `piix4_mem_quirk` now ignore their
dword read results like the pinned path. An ID-injected reference probe printed
`PIIX4 devres B base=0xfff0 end=0xffff`; the Rust regression observes the same
I/O error range and the corresponding memory-error range. Workspace job
`f7c192fea3eb` passed 2,487 tests, and final Q35 matrix job `1a5d22ae8803`
passed 20/20 with no retries. Evidence: `docs/evidence/smp-locking/pci-piix4-error-20261231/`.

PIIX4 `res_a` follow-up: `quirk_piix4_acpi` now ignores its `0x5c` dword read
result like the pinned path. A controlled ID-injected reference probe emitted
all eight devres prints after the forced error; the Rust dispatch regression
matches their order and ranges. Image `6886ca01…`, workspace job `65479d20c949`
(2,487 tests), and final Q35 matrix job `3be976c40c3f` (20/20, no retries).
Evidence: `docs/evidence/smp-locking/pci-piix4-res-a-error-20261231/`.

Registered ICH follow-up: the shared ACPI/GPIO byte reads and ICH7 generic
dword reads now ignore their read results like the pinned path. Natural ICH9
reference probes observed the `0x600..0x67f` ACPI claim, the controlled
`0x680..0x6bf` GPIO claim, and four `0xfffc`/`0xff` generic decodes. The Rust
dispatch regressions match those operations. Image `db17ccbd…`, workspace job
`e4e18b1a438f` (2,487 tests), and final Q35 matrix job `e19958b68157` (20/20,
no retries). Evidence: `docs/evidence/smp-locking/pci-ich-error-20261231/`.

ICH4/ICH6 declaration follow-up: the bounded LPC fixup table and ICH6 generic
decoder are implemented through live dispatch. Controlled ID-injected pinned
probes observed the ICH4 claims and ICH6 claims plus both generic decodes,
including the `0xff80`/`0xfff0` error ranges. Image `41f62422…`, workspace job
`2c5c102dfb32` (2,487 tests), and final Q35 matrix job `b219aa5c9df4` (20/20,
no retries). Evidence: `docs/evidence/smp-locking/pci-ich4-ich6-20261231/`.

ALI M7101 follow-up: the vendor-specific declaration and both region claims
are implemented through live dispatch. A controlled ID-injected pinned probe
observed `0x600..0x63f` and `0x680..0x69f`; Rust regressions also cover the
shared word-error ranges and resource parentage. Image `7df711f0…`, workspace
job `21a1daf9c3da` (2,487 tests), and final Q35 matrix job `caeb0dd56909`
(20/20, no retries). Evidence: `docs/evidence/smp-locking/pci-ali7101-20261231/`.

VIA VT82C586 follow-up: the revision-gated declaration and region claim are
implemented through live dispatch. Controlled ID/class-injected pinned probes
observed the enabled `0x600..0x6ff` claim and the `0xff00..0xffff` word-error
claim; Rust regressions also cover the disabled-revision control and resource
parentage. Image `37e6e33d…`, workspace job `5f570cf6cc95` (2,487 tests), and
final Q35 matrix job `bad3ef7d63de` (20/20, no retries). Evidence:
`docs/evidence/smp-locking/pci-via82c586-20261231/`.

VT82C686 follow-up: the declaration reuses the revision-gated VT82C586 leg and
adds HW-mon and SMB claims through live dispatch. Controlled ID/class-injected
pinned probes observed all three normal claims and the `0xff80..0xffff` HW-mon
error range; Rust regressions also cover the disabled-revision distinction and
all three region errors. Image `5f8d1204…`, workspace job `441995c4f950`
(2,487 tests), and final Q35 matrix job `eac35b700c08` (20/20, no retries).
Evidence: `docs/evidence/smp-locking/pci-via82c686-20261231/`.

VT8235 follow-up: the declaration and both PM/SMB claims are implemented through
live dispatch. A controlled ID-injected pinned probe observed `0x600..0x67f`
and `0x680..0x68f`; Rust regressions also cover both word-error ranges and
resource parentage. Image `10cf69ef…`, workspace job `08ab31924c1c` (2,487
tests), and final Q35 matrix job `c03a37028cb5` (20/20, no retries). Evidence:
`docs/evidence/smp-locking/pci-vt8235-20261231/`.

VT8237 follow-up: the final-fixup declaration, config-byte read/modify/write,
and informational renderer are implemented in the PCI dispatcher and payload.
A controlled ID-injected pinned boot emitted `Bypassing VIA 8237 APIC
De-Assert Message`; Rust regressions through `pci_apply_final_fixups` cover the
clear-bit write/print, already-set no-op, and width-specific read-error no-op.
Image `a3170006…` passes `xtask verify`, workspace job `98dac8d4f285` (2,501
tests), and final Q35 matrix job `d9da6664ff95` (20/20, no retries). Evidence:
`docs/evidence/smp-locking/pci-vt8237-20261231/`.

Still open: bridge/CardBus/IOV and other header-specific ID paths,
other ICH variants and header fixups (including Asus SMBus), other
configuration-read error variants, CPU/auxiliary and multi-ID
ACPI/OF MODALIAS,
devt/DEVTYPE/class/device-type variables, sysfs uevent show/store and
synthetic events, general userspace netlink socket syscalls, namespaces,
listener teardown, allocation-failure injection, and full RCU/IRQ/online,
early-timing, type-2 and other SMP gates. The VT8237 RESUME_EARLY declaration
and a non-golden Rust VM differential remain open; the golden Q35 stream-shape
gate rejects the controlled ID substitution (19 versus 20 prints).
