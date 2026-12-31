# ICH4/ICH6 LPC declaration milestone

Final image `41f62422a61ec02f55942c371b46cfc7013851574df028bc0b9e0d76220903ca`.

The golden Q35 LPC device is ICH9, so these are controlled ID-injected pinned
probes, not natural ICH4/ICH6 hardware parity. All reference jobs exited 4
because the probes intentionally killed the stopped VM after capture; they are
not passing reference suites.

- ICH4 normal job `f1f614e95b5e`: Linux claimed `0x600..0x67f` as
  `ICH4 ACPI/GPIO/TCO` and `0x680..0x6bf` as `ICH4 GPIO`.
- ICH4 error reference job `1c2ea0fcb764`: forced byte errors at `0x44` and
  `0x5c` produced the same two claims. The pointer diagnostic confirmed one
  device add and one hook entry. Earlier duplicate-entry attempts are retained
  as `ich4-error-attempt-*` and `ich4-error-diagnostic-*`, but are not parity
  evidence.
- ICH6 normal job `7577f65e568a`: Linux produced the ACPI/GPIO claims followed
  by `LPC Generic IO decode 1` at `0x600..0x67f` and decode 2 at
  `0x680..0x68f`.
- ICH6 error reference job `03d5efaca516`: forced dword errors at `0x84` and
  `0x88` produced decode 1 at `0xff80..0xffff` and decode 2 at
  `0xfff0..0xffff`; its backtrace confirmed one hook entry through
  `pci_fixup_device` and `pci_device_add`. The earlier ICH6 attempt is retained
  as `ich6-error-attempt-*`; the diagnostic run above is the parity record.

The Rust regressions drive `pci_fixup_device_header`. ICH4 normal and both
byte-error cases produce the same claims and resource parentage. ICH6 normal,
shared-byte-error, and each generic-error case match the corresponding claims,
labels, order, and ranges. Before the declarations were added, both new tests
failed with `fixups_run=0`; see `before.log` and `after.log`.

The bounded header table now contains 28 entries: video, PIIX4, ICH4, ICH6,
and ICH7 groups in the modeled declaration order. Other upstream header
fixups, including the Asus SMBus entries, remain outside this model.

Final workspace job `2c5c102dfb32`: **2,487 passed**, zero failed and zero
ignored across 409 result groups, with an exact staged-input match. The PCI
library has `test = false`; its 13 focused library tests and all 47 PCI
integration tests pass in debug and release. Final Q35 matrix job
`b219aa5c9df4`: **20/20 DIFF-PASS**, with all eight boots on attempt 1 and no
retries. Raw matrix records are under `matrix-final/`.

`xtask verify`, the byte-exact image round-trip, rustfmt, and PCI Clippy pass.
The payload compiles and retains its existing lint warnings; no new PCI or
renderer warning diagnostic was introduced.

Remaining limits: other header fixups (including Asus SMBus), other PCI
variants, general PCI parity, natural ICH4/ICH6 hardware, a Rust VM
fault-injection differential, and all previously recorded gates remain open.
