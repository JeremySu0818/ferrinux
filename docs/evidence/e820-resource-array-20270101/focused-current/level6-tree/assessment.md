# Level-6 IO-window census diagnosis

- Tested image: SHA-256 `aca5b7fca15c5dc0b3f96fc992ad1ba180b41b1e3bcfe7227393a922a6140d24` (immutable copy `/tmp/opencode/root-window-decoder-image-aca5b7fc.bin`).
- Tested ELF: SHA-256 `38e1f6917e094a2ba53827da7265c36135790d92715b0a157ad0aba392a9c86c`.
- The taken-branch probe (`branch-gdb.log`, SHA-256 `811105a2e186ff1446101f0dd2cc3a880b3b2026fcb6ea59682b98be54b5909b`) records `TAKEN 0x1096209 jne eflags=0x217`, followed by the level-6 panic with return `0x1093f8f`.
- At that branch, the live state is `sibling=0x1c`, `index=4`, `rec=0x11bae70`. The tree dump (`tree-launch.log`, SHA-256 `a36ef059bc53c2a6ef66b78177d494234b27fc7f54745360bbfcd01277be312e`; `tree-gdb.log`, SHA-256 `db3c9d4ce36f03b6e6fa9b0b429efeb0bc7d7bb6616d670763b9157cd0c81d78`) shows six children under PCI window 0 in address order:
  - `PNP0B00:00` `[0x70-0x77]`, flags `0x101`;
  - `vga+` `[0x3c0-0x3df]`, flags `0x100`;
  - `serial` `[0x3f8-0x3ff]`, flags `0x80000100`;
  - `QEMU0002:00` `[0x510-0x51b]`, flags `0x101`;
  - `0000:00:1f.0` `[0x600-0x67f]`, flags `0x100` (RID `0x1c`);
  - `0000:00:1f.3` `[0x700-0x73f]`, flags `0x40101` (RID `0x1f`).
- The gate at `kernel-x86-64/src/main.rs:36469-36479` expects only four entries and then requires a NIL sibling. It omits the two PCI BAR claims, so the first extra child (`0x1c`) triggers the panic. This is a stale census, not a missing or misplaced producer resource.
- Repair the expected array to six entries in the observed address order, including `0000:00:1f.0` with `IORESOURCE_IO` and `0000:00:1f.3` with `IORESOURCE_IO_16BIT_ADDR | IORESOURCE_SIZEALIGN`, while retaining the full range/flag/name checks and the final NIL-sibling requirement. Then rerun the affected and full workspace gates, build a fresh image, and boot again.

The probe scripts and raw logs are preserved in this directory. This is diagnostic evidence for the failed boot, not a passing gate or a live-parity claim.
