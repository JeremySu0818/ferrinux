# VIA VT8235 LPC declaration milestone

Final image `10cf69efd00b2b4185755eb36e6a478fb014b80ba9d92c92dfa48446ca5bf3e3`.

The golden Q35 device is not a VIA VT8235, so the pinned references used
controlled ID injection of vendor `0x1106`, device `0x3177`, and region words
`0x0600` at `0x88` and `0x0680` at `0xd0`. Both reference jobs exited 4 because
the probes intentionally killed the stopped VM after capture; they are not
passing reference suites.

- Normal job `7b68739c257b`: Linux claimed `0x600..0x67f` as `vt8235 PM` and
  `0x680..0x68f` as `vt8235 SMB`, in that order.
- Error job `c200d43d2827`: forcing the `0xd0` word read to fail produced
  `0xfff0..0xffff` for SMB while preserving the PM claim.

The Rust regression drives `pci_fixup_device_header` with the same vendor,
device, and region values. It checks both claims and their resource parentage,
plus the PM error range `0xff80..0xffff` and the SMB error range
`0xfff0..0xffff`. Before the declaration was added, the test failed with
`fixups_run=0`; see `before.log` and `after.log`.

The bounded header table now has 32 entries, with VT8235 after VT82C686 in the
modeled declaration order. Other upstream header fixups, including Asus SMBus,
remain outside this model.

Final workspace job `08ab31924c1c`: **2,487 passed**, zero failed and zero
ignored across 409 result groups, with an exact staged-input match. The PCI
library has `test = false`; its 17 focused library tests and all 47 PCI
integration tests pass in debug and release. Final Q35 matrix job
`c03a37028cb5`: **20/20 DIFF-PASS**, with all eight boots on attempt 1 and no
retries. Raw matrix records are under `matrix-final/`.

`xtask verify`, the byte-exact image round-trip, rustfmt, and PCI Clippy pass.
The payload compiles and retains its existing lint warnings; no new PCI
diagnostic was introduced.

Remaining limits: natural VIA hardware, a VT8235-specific Rust VM
fault-injection differential, other header fixups and PCI variants, general
PCI parity, and all previously recorded gates remain open.
