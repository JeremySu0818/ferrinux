#!/usr/bin/env python3
"""Compare selected, timestamp-independent boot observations."""
from pathlib import Path
import re
import sys

TOKENS = (
    "ACPI: APIC ACPI table found in initrd",
    "ACPI: No IOAPIC entries present",
    "ACPI: Using ACPI for processor",
    "Intel MultiProcessor Specification",
    "MPTABLE:",
    "IOAPIC[",
    "CPU topo: Allowing",
    "ACPI: setting ELCR",
    "..TIMER:",
    "smp: Brought up",
    "smpboot: Total",
    "ACPI: Using PIC for interrupt routing",
    "acpi PNP0C01:00: Reserved",
    "pnp: PnP ACPI init",
    "ACPI: IRQ 4 override",
    "pnp: PnP ACPI: found",
    "clocksource: acpi_pm:",
    "i8042: PNP:",
    "serio: i8042",
    "rtc_cmos",
    "input: AT Translated",
    "input: ImExPS/2",
    "FERRINUX-INIT:",
    "FERRINUX-PANIC-MODEL:",
)

def lines(path):
    result = []
    for line in Path(path).read_text(errors="replace").splitlines():
        line = re.sub(r"^\[[^]]+\] ", "", line)
        if any(token in line for token in TOKENS):
            result.append(line)
    return result

if len(sys.argv) != 3:
    raise SystemExit("usage: compare_key_lines.py REFERENCE LOG RUST LOG")
a, b = lines(sys.argv[1]), lines(sys.argv[2])
print("REFERENCE")
print("\n".join(a))
print("RUST")
print("\n".join(b))
print("KEY-SEQUENCE-MATCH", a == b)
if a != b:
    import difflib
    print("\n".join(difflib.unified_diff(a, b, fromfile="reference", tofile="rust", lineterm="")))
    raise SystemExit(1)
