# Late MPC and no-IO-APIC MPS evidence

Status: partial implementation; `smp` remains active/`recheck`. No full-parity or fallback-completion claim is made.

## Inputs and identity

- Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
- QEMU: 11.1.4, q35/qemu64, 2048 MiB, four CPUs unless noted.
- Candidate image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256 `e147c9e11605d746ee2d8420c29f5a04aaf55627e6db8cf46709b55a693364ac`.
- Build job `0423bd060dbc` produced that image and verified a byte-exact decompression round trip; its raw log and build record are `payload-final.log` and `payload-final-record.json`.
- Workspace job `2c0138d6fc7c` passed 2,232 tests in 381 result lines, with no failed or ignored tests. The original log is `workspace-final.log.gz`; its recorded snapshot matches the five staged Rust files.
- `image.sha256` records the image identity used for the successful boots and the normal matrix launch.

## Valid no-IO-APIC fixture

`noioapic-all-enabled.cpio` has SHA-256 `be068436283749f6b45b0df6e9d327ff8ef7df934447a14e7501564471d3cc1c`. Its initrd APIC override is 144 bytes with a 32-bit length of 144 and checksum zero. It contains four enabled LAPIC entries and no type-1 IO-APIC entry. Two six-byte type-4 NMI entries preserve the original length and produce the three visible LAPIC_NMI records.

The pinned reference log is `reference-all-enabled.log` with metadata in `reference-all-enabled.log.meta`. It accepts the APIC override, reports `No IOAPIC entries present`, retains `Using ACPI for processor (LAPIC) configuration information`, runs the late MPS walk, registers the MPS IO-APIC, allows four present CPUs, and uses PIC routing.

The candidate log is `rust-final.log` with metadata in `rust-final.log.meta`. It reaches `FERRINUX-INIT: done, requesting orderly shutdown` with four CPUs. The timestamp-independent MPS, PIC, PnP, i8042, RTC, and init observations match the reference. BogoMIPS values are timing-dependent. The AT-keyboard/RTC lines have different asynchronous ordering; pinned reference captures also contain both orders, and the payload documents its single-thread interposition. This is not claimed as byte-exact log parity.

## Neighboring disabled-CPU control

`noioapic-disabled-cpu3.cpio` has SHA-256 `07010abe407179901076fd8250dbc1e3efc649afc27616ec2e379a74d8cff049`; it differs by CPU3 LAPIC flags `0x2` (online-capable but not enabled). The reference log `reference-disabled-cpu3.log` allows three present CPUs plus one hotplug CPU, brings up three CPUs, and later prints `ACPI: CPU3 has been hot-added`.

The candidate log `rust-final-disabled.log` reaches orderly shutdown with the same `3 present + 1 hotplug` topology and PIC routing, but does not emit the hot-add event. Production hot-add/RCU/uevent work remains open.

## Rejected attempts

Jobs `212a11a0657a`, `2a9ec137f1c7`, and `93b004e90027` passed process exit checks but are not valid differential oracles. Their raw logs (`rejected-short-reference.log`, `rejected-same-length-reference.log`, and `rejected-ordered-reference.log`) contain `ACPI OVERRIDE: File length does not match table length` and show the original IO-APIC. The generator incorrectly treated the ACPI 32-bit length/checksum layout as MPC's 16-bit layout. Do not use those jobs as no-IO-APIC evidence.

## Remaining open work

- Full unknown-entry dump/continuation and hex-dump parity, default MPS configuration construction, and malformed-MPC extent behavior.
- Repeated `register_lapic_address` and topology warning behavior, production outgoing-CPU RCU/uevent and hot-add completion, full MSI/proc/sysfs verification, and the other active SMP obligations.
- Normal matrix job `f6a86c918480` passed 20/20 checks on the first attempt for all eight boots. Raw logs, metadata, attempt ledger, and all 20 `DIFF-PASS` comparisons are under `matrix-final/`; every log has the completion marker and the exact candidate image hash.
