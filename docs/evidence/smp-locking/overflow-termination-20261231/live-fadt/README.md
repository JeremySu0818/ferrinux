# Live FADT reset-register witness

The GDB control changes only disposable VM memory; it does not modify either
kernel image or the pinned source. The reference is stopped at `acpi_reboot`
and its already-copied `acpi_gbl_FADT.reset_register.address`/`reset_value` are
changed from `0xcf9`/`0x0f` to `0x501`/`0x31`. The candidate is stopped at
`f5_emergency_restart`; the control walks `F15_LIST`, finds the indexed FACP
descriptor, patches that table's GAS and value, and recomputes the table
checksum.

Both sides then write through the modified live register to the ISA
debug-exit device and exit QEMU with status `99`. A hard-coded `0xcf9`/`0x0f`
implementation would instead reset through the ordinary FADT port and produce
status `0`. The candidate log records the before/after values and the reference
log records the patched ACPI global. `run_probe.py`, both GDB scripts, and the
raw logs are preserved here.

This witness covers the System-IO reset path only. It does not close the
System-memory/PCI reset-register producers or the EFI/BIOS fallback gates.
