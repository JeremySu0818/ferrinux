# PCI PIIX4 `res_a` error milestone

Final image `6886ca01b59e2b23f17cacb729918c3859397121f88a1a4130bc4330473586d6`.

- A controlled pinned Q35 gdb probe injected the PIIX4 ID `0x7113` through the
  normal ID-read wrapper and forced the `0x5c` dword read to fail. The wrapper
  published `0xffffffff`; Linux then emitted devres B, C, E, F, G, H, I and J in
  that order. B/C/E/G/I/J used `0x40..0x47`; F/H used
  `0x100000..0x13ffff`. The probe supplied the same deterministic devres values
  to both sides. See `reference-gdb.log` and its script.
- Reference job `c18766b31bf4` exited 4 because the probe intentionally killed
  the stopped VM after capturing the sequence; it is not a passing reference
  suite. The raw QEMU log and metadata are preserved alongside the GDB record.
- The Rust regression drives `pci_fixup_device_header` and the real PIIX4
  fixup. With normal `res_a=0`, it emits B, C, I and J. With the forced error it
  emits all eight prints with the same ranges as the reference. Before the fix,
  the error case emitted no devres prints; see `before.log` and `after.log`.
- Final workspace job `65479d20c949`: **2,487 passed**, zero failed and zero
  ignored across 409 result groups. The original gzip exactly matches the
  staged Rust/tools inputs. The PCI library has `test = false`, so its eight
  focused library tests are recorded separately in `lib-debug.log` and
  `lib-release.log`; all 47 PCI integration tests also pass in both profiles.
- Final Q35 matrix job `3be976c40c3f`: **20/20 DIFF-PASS**. All eight boots
  reached the model on attempt 1 with no retries. Raw logs, metadata and
  comparisons are under `matrix-final/`.
- `xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
  and `build.log`. PCI Clippy is clean. The payload retains its existing lint
  warnings; no new PCI diagnostic was introduced.

The production change removes only the premature `res_a` read-error return in
`quirk_piix4_acpi`, matching `drivers/pci/quirks.c:831-860`. ICH paths (including
the unregistered ICH4/ICH6 fixup declarations), other PCI configuration/header
variants, general PCI parity, and a Rust VM fault-injection differential remain
open.
