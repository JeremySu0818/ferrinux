# Failed PNP-tree probe for job 109f0f689769

- Job exit status: `1`; this was a diagnostic launcher failure, not a passing
  boot or a clean probe. GDB reached `panic_model_pnp_resource_window` and
  dumped the resource tree, then its Python model-name loop attempted a
  zero-length read and raised `ValueError: Argument 'count' should be greater
  than zero`. The guest was detached; no source or image was changed.
- Tested image SHA-256:
  `fb6db493fcf67e164d6b6bd72a43d40c48937e8da0457797b53b7e5cc8eaeeef`;
  tested ELF SHA-256:
  `259bf0b87ca0dd40dd6995c4114e41da59a173d01029a3b4d1b551e986c0bf08`.
  Both match `probe.json` and the current files. The initramfs hash is
  `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
  No unstaged changes existed under `rust`, `tools`, or `tests`.
- The raw tree output is usable despite the later script error:
  - IO root children are window 0 (RID 13), `PCI conf1` (RID 12), and window
    1 (RID 14). The two PCI Bus windows have flags `0x200100`, while the
    pinned reference has `0x200101` (`IORESOURCE_IO_16BIT_ADDR` missing).
  - Window 0 has five children in address order: `PNP0B00:00` `[0x70-0x77]`,
    `vga+` `[0x3c0-0x3df]`, `QEMU0002:00` `[0x510-0x51b]`, ICH quirk
    `[0x600-0x67f]`, and SMBus BAR4 `[0x700-0x73f]`.
  - `PCI conf1` has no children. Window 1 has e1000 BAR2 `[0xc040-0xc05f]`
    and AHCI BAR4 `[0xc060-0xc07f]`, both with flags `0x40100`.
- The current PNP assertion expects only three window-0 children and targets
  `PCI conf1` as though it were window 1. The live tree therefore confirms
  both a stale bounded expectation and missing flag bits in the producers.
  The next edit must preserve the real children and correct the ACPI/BAR flag
  producers rather than deleting resources or weakening the gate.
- Original receipt, raw serial/GDB logs, and probe scripts are preserved. A
  follow-up probe should skip zero-length model names if more model evidence
  is needed; the resource-tree evidence above is already sufficient for the
  first repair.
