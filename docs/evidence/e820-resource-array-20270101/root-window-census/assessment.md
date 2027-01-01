# Pinned root-window census (job 8ac08773a268)

- Job exit status: 0. GDB stopped at `pnpacpi_init`, dumped both resource trees, and killed the disposable VM cleanly. `probe.json` records QEMU exit 0.
- Reference bzImage SHA-256: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.
- Initramfs SHA-256: `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
- Root ACPI object captured at `acpi_pci_root_add`; at `pnpacpi_init`, `physical_node_count=1`, with one physical-node list entry (`list_next == list_prev`).
- All six root MEM/IO windows are present with name `PCI Bus 0000:00`: IO `[0x0000-0x0cf7]`, `[0x0d00-0xffff]`; MEM `[0xa0000-0xbffff]`, `[0x80000000-0xafffffff]`, `[0xc0000000-0xfebfffff]`, `[0x100000000-0x8ffffffff]` (the last range is the 2048 MiB probe geometry). Their parent is the corresponding global root.
- The `[0xc0000000-0xfebfffff]` MEM window contains the PCI device BAR children. The IO windows contain the legacy children and PCI claims. `PCI conf1` remains a separate ioport-root child.
- `PNP0C01:00` is nested under the E820 `Reserved` `[0xb0000000-0xbfffffff]` record. `System ROM` is nested under the E820 `Reserved` `[0xf0000-0xfffff]` record. IOAPIC and the other root children retain their pinned links.
- No duplicate `PNP0A08:00` platform-resource set is present. This is the reference observation required for the candidate's original-object insertion and physical-node guard.

Raw GDB output, serial log, probe receipt, and launcher log are preserved beside this file. Absolute addresses are observations, not values to reproduce in Rust.
