# PCI PIIX4 devres error milestone

Final image `292b8297206de76e8867fd109d1b9b9f783a7bec2cd7edf643ac79ef68ba1ca0`.

- A controlled pinned Q35 gdb probe injected the PIIX4 ID `0x7113` through the
  normal ID-read wrapper, then forced the devres B dword read error. Linux
  printed `PIIX4 devres B base=0xfff0 end=0xffff`. The ID injection is explicit;
  the golden Q35 LPC device is ICH9 and does not naturally produce this quirk.
  See `reference-final-gdb.log`, its script, and `reference-final-qemu.log`.
- The Rust regression drives the real `piix4_io_quirk` and `piix4_mem_quirk`
  operations. Normal I/O and memory cases produce their expected prints; the
  forced-error cases produce `0xfff0..0xffff` and `0xffc00000..0xffffffff`.
  Before the fix both error cases returned without printing; see `before.log`
  and `after.log`.
- Final workspace job `f7c192fea3eb`: **2,487 passed**, zero failed and zero
  ignored across 409 result groups. The original gzip exactly matches the
  staged Rust/tools inputs.
- Final Q35 matrix job `1a5d22ae8803`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata, and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`. Focused debug/release library tests and all 47 PCI integration
  tests pass. PCI Clippy is clean; the payload retains its existing lint warnings.

The production change removes only the premature dword-read returns in
`piix4_io_quirk` and `piix4_mem_quirk`, matching `drivers/pci/quirks.c`.
The separate `quirk_piix4_acpi` `res_a` path, ICH paths, other PCI config
variants, general PCI parity, and a Rust VM fault-injection differential remain
open.
