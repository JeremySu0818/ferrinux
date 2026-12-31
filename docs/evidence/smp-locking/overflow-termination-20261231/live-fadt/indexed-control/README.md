# Indexed-FADT discriminating control

At the candidate's `f5_emergency_restart` breakpoint, `run_probe.py` copies the
original FACP to a separate identity-mapped test extent, changes only the copy's
reset register to `0x501`/`0x31`, appends a second descriptor, and selects it
through `F15_GLOBALS.fadt_index`.

The final run selected original index `0` and appended index `7`, copied the
table to `0x7ff00000`, and exited QEMU `99`. A first-FACP implementation would
have used the original `0xcf9`/`0x0f` register and exited `0`, so this is a
direct discriminator for the indexed lookup. The GDB script, candidate log,
QEMU log, and reproducer are preserved here.

The initial harness attempt used an address above the RAM window and was
rejected before the reset path; it is retained separately under
`../../diagnostics/indexed-control-initial/` and is not a passing result.
