# Initrd ACPI overrides and CPU hot-add registration — 2026-12-30

## Scope

This candidate is incomplete and remains on `main` at base HEAD
`d39677a44a536c67fea77f95ec671641ab9d188c`; the Linux pin is
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`. It adds:

- uncompressed-newc initramfs acceptance and early `acpi_table_upgrade`
  discovery/validation/copying into stable memblock-owned storage;
- physical initrd table override selection by signature, OEM identity, and
  strictly newer OEM revision, with install-time diagnostics;
- the correct FADT `minor_revision` offset (131), possible-versus-present CPU
  registry counts, and the disabled-assignment count fix;
- hot-add map/publication, vendor-gated `_PDC`, offline CPU-device registration,
  companion binding, and post-eject cleanup through the live notification path.

The normal harness has no initrd overrides. The uncompressed override fixture is
only a disposable differential input; it is not a production fixture assertion.

## Verified results

- Final workspace job `cb170c17381e`: exit 0; **2,179 passed, 0 failed, 0 ignored**.
  The raw log is `workspace-final2.log.gz`. Its 13 staged Rust blob IDs exactly
  match `workspace-final2-inputs.txt` and the current index, and its base/reference
  lines match the HEAD and Linux pin above. The job was inspected and ACKed;
  `workspace-final2-job.json` and `workspace-final2-driver.log.gz` are preserved.
  Earlier `a0f8ca82b8c6` and `2fecf24e24c8` runs are retained as historical
  evidence, not as the final snapshot.
- Current build/verify record:
  `dist/build-record-hotadd-final-20261230.json`; image SHA-256
  `86357050afb90e10fe9dea7621276a07c44f8a5a4dd687de7b30e2da753b9e18`.
  `xtask verify` passed. Release tests and host/target Clippy passed on the
  final snapshot. Matrix job `39d07760de78` failed 18/20 because two serial
  captures were truncated; independent retries of both boots passed all
  affected comparisons. Full retry job `2930454692bc` then passed **20/20
  DIFF-PASS**, with all eight boots complete on attempt 1, all panic-free, and
  all metadata naming image `86357050…`; the shortest log has 390 lines. The
  failed capture and retry evidence are preserved in `matrix-failed-20261230.tar.gz`
  and `matrix-retry-20261230.tar.gz`.
- Uncompressed-initrd differential (`reference-override-*.log.gz`, `rust-override-*.log.gz`):
  both implementations discover APIC/FACP in the initrd, install replacements at
  `0x7ffde000`/`0x7ffde090`, report `3 present CPUs plus 1 hotplug CPUs`, emit
  `ACPI: CPU3 has been hot-added`, and return `_OST` source 1/status 0.
- Independent Rust state probe (`rust-state-*.log.gz`): possible mask is `0xf` before
  and after insertion; present changes `0x7 -> 0xf`; online remains `0x7`;
  CPU3's architecture ID becomes 3. The normal control (`rust-normal-*.log.gz`) stays
  at `0x7` and emits the expected LAPIC mapping diagnostic without a panic.
- Reference GDB (`reference-bind-gdb.log.gz`) observes online `0x7`, present `0xf`,
  possible `0xf` at `acpi_bind_one`. Separate mapping/registration traces show
  the same online value at `register_cpu`; no `cpu_up` call was observed in the
  successful hot-add probe. Thus this candidate does **not** claim an automatic
  online transition. The earlier assumption that one was required is recorded
  as contradicted by the fresh differential evidence.

## Open gates

The active `smp` obligation remains **recheck**. Permanent production `call_rcu`
production/migration, remove/reinsert (both disposable controls still abort
inside QEMU before a `device_add` response), general AML forms, `maxcpus>4`,
real scheduler/IRQ interleaving, IOAPIC misroute statistics, W+X parity, and
registry/descriptor/physical-node lifetime work remain open. Unused initrd
override tables still need the later `acpi_table_initrd_scan` installation path;
allocation-failure warning fidelity and Intel/Centaur idle-override `_PDC`
capability handling also remain to be reviewed. No acceptance or closure is
claimed from the successful registration probe alone.
