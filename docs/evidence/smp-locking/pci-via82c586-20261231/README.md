# VIA VT82C586 LPC declaration milestone

Final image `37e6e33d7dc25fd94aa55a8a377fad56980b19f5094511c756d672cfc3207067`.

The golden Q35 device is not a VIA VT82C586, so the pinned references used
controlled ID injection of vendor `0x1106`, device `0x3040`, class/revision
`0x06010010`, and region word `0x0600` at `0x48`. Both reference jobs exited 4
because the probes intentionally killed the stopped VM after capture; they are
not passing reference suites.

- Normal job `3f03a9a8cc3f`: with revision bit `0x10`, Linux claimed
  `0x600..0x6ff` as `vt82c586 ACPI`.
- Error job `07ae8c821dcd`: forcing the `0x48` word read to fail produced the
  shared wrapper's aligned `0xff00..0xffff` claim with the same label.

The Rust regression drives `pci_fixup_device_header` with the same vendor,
device, revision, and region values. It checks the disabled-revision no-claim
control, the enabled claim and resource parentage, and the forced word-error
range. Before the declaration was added, the test failed with `fixups_run=0`;
see `before.log` and `after.log`.

The bounded header table now has 30 entries, with VIA VT82C586 after the ICH7
group in the modeled declaration order. Other upstream header fixups,
including Asus SMBus, VT82C686, and VT8235, remain outside this model.

Final workspace job `5f570cf6cc95`: **2,487 passed**, zero failed and zero
ignored across 409 result groups, with an exact staged-input match. The PCI
library has `test = false`; its 15 focused library tests and all 47 PCI
integration tests pass in debug and release. Final Q35 matrix job
`bad3ef7d63de`: **20/20 DIFF-PASS**, with all eight boots on attempt 1 and no
retries. Raw matrix records are under `matrix-final/`.

`xtask verify`, the byte-exact image round-trip, rustfmt, and PCI Clippy pass.
The payload compiles and retains its existing lint warnings; no new PCI
diagnostic was introduced.

Remaining limits: natural VIA hardware, a VIA-specific Rust VM
fault-injection differential, the disabled-revision reference control, other
header fixups and PCI variants, general PCI parity, and all previously
recorded gates remain open.
