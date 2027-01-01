# Successful diagnostic stop for job dd0d0befea60

- Job exit status: `0`; `probe.json` records `diagnostic_expected_stop=true`.
  This is a successful read-only probe of the known failure, not a passing
  kernel boot or a workspace/payload gate. GDB intentionally killed the guest
  at the PCI panic breakpoint; the resulting remote-disconnect message is
  preserved in `gdb.log`.
- Tested image SHA-256:
  `f045d85514af331a17f78186a0da148a8546f06f309d82984ef672edf0111c94`;
  tested ELF SHA-256:
  `2fd7f0997bb7e130ea8b39f2049458a18523bc78d0a55f22c64f930b9cdbe891`.
  Both match `probe.json` and the current files. The initramfs hash is
  `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
  No unstaged changes existed under `rust`, `tools`, or `tests` at inspection.
- Conditions match the failed regular 4096 MiB boot: q35, `qemu64`, 4096 MiB,
  4 CPUs, the same command line and shared initramfs in a disposable VM.
- `gdb.log` records:
  - `ENTRY disabled=0 root_ready=1 bus=0 ndev=0 nprints=8`;
  - `WALK_DONE ... walked=9 direct_iomem=13 direct_io=3 ndev=0 nprints=8`;
  - `PANIC_PCI ... walked_r12=9 direct_iomem=13 direct_io=3 ...`;
  - no `COUNT_OK` breakpoint hit.
- The failing predicate is therefore the pre-scan `walk_mem_res` cross-check
  in `mb37f_pci_enumeration_window`, before the print-ring clear or PCI scan.
  The unfiltered direct iomem-child census includes non-BUSY ACPI MEM windows;
  pinned `walk_mem_res` requires `IORESOURCE_MEM | IORESOURCE_BUSY`.
- The candidate serial log stops at the root-window announcements because the
  probe stopped at panic entry. The original job receipt and both probe
  scripts are preserved beside this assessment.

The repair must retain the unfiltered before/after root-hygiene counts and
make the traversal cross-check use the same matching semantics as pinned
`walk_mem_res`, including nested resources. A host regression and fresh live
boots are required after the edit.
