# Repeated LAPIC/topology warnings — 2026-12-30

Status: partial implementation; `smp` remains active/`recheck`. No full warning,
stack-trace, fallback, or SMP parity claim is made.

## Pinned branch and counterexample

Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

With two MADTs and `acpi_apic_instance=3`, the selected MADT is absent. The
pinned early MPS pass registers the LAPIC and boot APIC. Late ACPI then prints
`ACPI: No APIC-table, disabling MPS` and clears `smp_found_config`.
`init_apic_mappings` reaches the x86_64 `detect_init_APIC` arm and registers the
architectural default LAPIC address again. Its fixmap read calls
`apic_read_boot_cpu_id`, which calls `topology_register_boot_apic` again.

The two `WARN_ON_ONCE` expansions have independent call-site state. The first
registration does not warn; the second warns once at each site and still
performs the address assignment, MMIO read, boot-ID assignment, and
`topo_register_apic` operation. Later true conditions retain the C macro's
condition result but suppress another warning.

The pre-fix candidate image `e147c9e1…` reached orderly shutdown but emitted
neither warning (`before.log`). The final image `7044a55426d48da6dadcfedbb83fde0af67eee7a1882162838e02b3738615f92`
emits one warning at each site, in the order HPET -> LAPIC warning -> topology
warning -> CPU topology (`after.log` and `after.log.meta`), and reaches orderly
shutdown. The valid-MADT control emits no warnings and also reaches orderly
shutdown (`valid-control.log`). Earlier pre-guard probe logs are preserved as
`probe-pre-guard*`; they are not final-image evidence.

## Warning-format boundary

The payload currently renders the stable warning identity and source location:

- `arch/x86/kernel/apic/apic.c:2098`, `register_lapic_address`
- `arch/x86/kernel/cpu/topology.c:284`, `topology_register_boot_apic`

It does not fabricate the reference build's `cut here` framing, RIP offsets,
instruction bytes, register values, or C call trace. Those details remain an
explicit open obligation. The warning severity, per-site once behavior, caller
order, and real registration effects are the scope of this change.

## Verification record

- Focused host regressions: `rust/kernel/printk/tests/warn_once.rs` covers
  independent call sites, false-condition handling, repeated true conditions,
  and preservation of the macro condition result.
- Workspace jobs `b3820abfa7ac` and `d2dba59ebeeb` passed earlier snapshots;
  their raw logs and exact input IDs were inspected and preserved as
  `workspace.log.gz` and `workspace-final.log.gz`.
- Final workspace job `ba4307754bca` passed 2,234 tests with zero failures and
  zero ignored tests for the final source snapshot. Its raw log is
  `workspace-final2.log.gz`; the staged input IDs and receipt digest were
  checked before acknowledgement.
- Final payload build record `build-record-final2.json`, image identity
  `image.sha256`, and `verify-final2.log` are preserved. `xtask verify` passed
  on image `7044a55426d48da6dadcfedbb83fde0af67eee7a1882162838e02b3738615f92`.
- Full pinned-QEMU matrix job `5690d58c78d0` passed **20/20 DIFF-PASS** on that
  image. All eight boots reached orderly shutdown on attempt 1 with QEMU
  11.1.4 and QEMU exit 99; raw logs, metadata, attempts, and comparisons are in
  `matrix-final2/`. The normal matrix emitted no repeated warnings.
- Target Clippy completed for `kernel-x86-64` with the existing payload warning
  set; release `printk` tests passed 30 tests (including the two new regressions).
  The default and malformed MPC paths, full warning stack dumps, hot-add/RCU/
  uevent, MSI/proc verification, and other SMP gates remain open.
