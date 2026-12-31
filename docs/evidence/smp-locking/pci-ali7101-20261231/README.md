# ALI M7101 LPC declaration milestone

Final image `7df711f0b948fb18f4cc4d093690070bb73a78f9171a2a494ec308f01defc27d`.

The golden Q35 device is not an ALI M7101, so the pinned reference used a
controlled ID injection of vendor `0x10b9`, device `0x7101`, with region words
`0x0600` at `0xe0` and `0x0680` at `0xe2`. Reference job `1e572117c411`
exited 4 because the probe intentionally killed the stopped VM after capture;
it is not a passing reference suite. Linux claimed `0x600..0x63f` as
`ali7101 ACPI` and `0x680..0x69f` as `ali7101 SMB`, in that order.

The Rust regression drives `pci_fixup_device_header` with the same vendor,
device, and region values. It checks both claims and their resource parentage.
Forced word errors at `0xe0` and `0xe2` produce the shared wrapper's aligned
error ranges: `0xffc0..0xffff` for the 64-byte ACPI region and
`0xffe0..0xffff` for the 32-byte SMB region, while the other claim remains
unchanged. Before the declaration was added, the test failed with
`fixups_run=0`; see `before.log` and `after.log`.

The bounded header table now has 29 entries, with ALI before PIIX4 and the
other modeled groups in declaration order. Other upstream header fixups,
including Asus SMBus, remain outside this model.

Final workspace job `21a1daf9c3da`: **2,487 passed**, zero failed and zero
ignored across 409 result groups, with an exact staged-input match. The PCI
library has `test = false`; its 14 focused library tests and all 47 PCI
integration tests pass in debug and release. Final Q35 matrix job
`caeb0dd56909`: **20/20 DIFF-PASS**, with all eight boots on attempt 1 and no
retries. Raw matrix records are under `matrix-final2/`.

`xtask verify`, the byte-exact image round-trip, rustfmt, and PCI Clippy pass.
The payload compiles and retains its existing lint warnings; no new PCI
diagnostic was introduced.

Remaining limits: natural ALI hardware, an ALI-specific Rust VM
fault-injection differential, other header fixups and PCI variants, general
PCI parity, and all previously recorded gates remain open. The shared
`quirk_io_region` error differential is used for the word-error behavior; no
new ALI VM error differential is claimed.
