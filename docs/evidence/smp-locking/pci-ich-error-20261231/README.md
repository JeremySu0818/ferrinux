# Registered ICH read-error milestone

Final image `db17ccbdf5affd5e9edbdcc6a3a6d5fecf8c010291cb41f47fc7fdfe918289f6`.

The pinned Q35 ICH9 device provides a natural producer for the registered
ICH7–ICH10 fixup path. Three controlled gdb probes forced configuration-read
errors; each reference job exited 4 because the probe intentionally killed the
stopped VM after capturing the observation, not as a passing reference suite.

- ACPI byte error at `0x44`: Linux claimed `0x600..0x67f` as
  `ICH6 ACPI/GPIO/TCO` (`acpi-reference-gdb.log`).
- GPIO byte error at `0x4c`, with the region word controlled to `0x680`:
  Linux claimed `0x680..0x6bf` as `ICH6 GPIO`
  (`gpio-reference-gdb.log`).
- Dword errors at `0x84`, `0x88`, `0x8c` and `0x90`: Linux printed all four
  `ICH7 LPC Generic IO decode` messages with `base=0xfffc` and `mask=0xff`
  (`generic-reference-gdb.log`).

The Rust regressions drive `pci_fixup_device_header` and the real registered
fixup. Normal and forced-error ACPI cases both claim `0x600..0x67f`; normal and
forced-error GPIO cases produce the ACPI and GPIO claims in order with the same
ranges. The generic tests cover each register independently: normal input gives
`base=0, mask=3`, while its forced error gives `base=0xfffc, mask=0xff` without
suppressing the other decodes. Resource parentage and print order are asserted.
Before the fix, the ACPI and GPIO error cases lost their claims and the generic
error case omitted its decode; see `before.log` and `after.log`. The regression
exercises all four generic registers after the fix.

Final workspace job `e4e18b1a438f`: **2,487 passed**, zero failed and zero
ignored across 409 result groups, with an exact staged-input match. The PCI
library has `test = false`; its 11 focused library tests and all 47 PCI
integration tests pass in debug and release. Final Q35 matrix job
`e19958b68157`: **20/20 DIFF-PASS**, with all eight boots on attempt 1 and no
retries. Raw matrix records are under `matrix-final/`.

`xtask verify` and the byte-exact image round-trip pass; see `build-record.json`
and `build.log`. PCI Clippy is clean. The payload retains its existing lint
warnings; no new PCI warning diagnostic was introduced.

The production change removes only the premature read-error returns in the
shared `ich6_lpc_acpi_gpio` byte reads and `ich7_lpc_generic_decode` dword read,
matching `drivers/pci/quirks.c:910-924` and `:969-1004`. Unregistered ICH4/ICH6
fixup declarations and the ICH6-specific generic decoder, other PCI variants,
general PCI parity, a combined Rust VM fault-injection differential, and all
other open gates remain unclaimed.
