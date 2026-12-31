# VIA VT82C686 LPC declaration milestone

Final image `5f8d1204f10f7b93a9f98809f0e816bd61bf0775ec94b829109429a3b9087011`.

The golden Q35 device is not a VIA VT82C686, so the pinned references used
controlled ID injection of vendor `0x1106`, device `0x3057`, class/revision
`0x06010010`, and region words `0x0600` at `0x48`, `0x0700` at `0x70`, and
`0x0780` at `0x90`. Both reference jobs exited 4 because the probes
intentionally killed the stopped VM after capture; they are not passing
reference suites.

- Normal job `76782c8c9146`: Linux claimed `0x600..0x6ff` as `vt82c586 ACPI`,
  `0x700..0x77f` as `vt82c686 HW-mon`, and `0x780..0x78f` as `vt82c686 SMB`,
  in that order.
- Error job `226e5acd689c`: forcing the `0x70` word read to fail produced
  `0xff80..0xffff` for HW-mon while preserving the other two claims.

The Rust regression drives `pci_fixup_device_header` with the same vendor,
device, revision, and region values. It checks the disabled-revision control
(only VT82C586 is suppressed; HW-mon and SMB remain), the enabled three-claim
sequence and resource parentage, and each region's word-error range. Before
the declaration was added, the test failed with `fixups_run=0`; see
`before.log` and `after.log`.

The bounded header table now has 31 entries, with VT82C686 after VT82C586 in
the modeled declaration order. Other upstream header fixups, including Asus
SMBus and VT8235, remain outside this model.

Final workspace job `441995c4f950`: **2,487 passed**, zero failed and zero
ignored across 409 result groups, with an exact staged-input match. The PCI
library has `test = false`; its 16 focused library tests and all 47 PCI
integration tests pass in debug and release. Final Q35 matrix job
`eac35b700c08`: **20/20 DIFF-PASS**, with all eight boots on attempt 1 and no
retries. Raw matrix records are under `matrix-final/`.

`xtask verify`, the byte-exact image round-trip, rustfmt, and PCI Clippy pass.
The payload compiles and retains its existing lint warnings; no new PCI
diagnostic was introduced.

Remaining limits: natural VIA hardware, a VT82C686-specific Rust VM
fault-injection differential, the disabled-revision reference control, other
header fixups and PCI variants, general PCI parity, and all previously
recorded gates remain open.
