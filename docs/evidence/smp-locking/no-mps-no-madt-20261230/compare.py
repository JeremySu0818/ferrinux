#!/usr/bin/env python3
"""Compare the timestamp-independent no-MPS/no-MADT boot observations."""
from pathlib import Path
import difflib
import re
import sys

TOKENS = (
    "ACPI: BIOS bug: multiple APIC/MADT found",
    "ACPI: If \"acpi_apic_instance=0\"",
    "CPU topo:",
    "APIC: ACPI MADT or MP tables are not detected",
    "APIC: Switch to virtual wire mode setup with no configuration",
    "Not enabling interrupt remapping due to skipped IO-APIC setup",
    "smp: Brought up",
    "smpboot: Total of 1 processors activated",
    "FERRINUX-INIT:",
    "FERRINUX-PANIC-MODEL:",
)


def selected(path):
    result = []
    for line in Path(path).read_text(errors="replace").splitlines():
        line = re.sub(r"^\s*\[[^]]+\]\s?", "", line)
        if any(token in line for token in TOKENS):
            line = re.sub(r"\d+\.\d+ BogoMIPS", "<timing> BogoMIPS", line)
            result.append(line)
    return result


if len(sys.argv) != 3:
    raise SystemExit("usage: compare.py REFERENCE_LOG RUST_LOG")
reference, rust = (selected(path) for path in sys.argv[1:])
print("REFERENCE_KEY_LINES", len(reference), "RUST_KEY_LINES", len(rust))
print("KEY-SEQUENCE-MATCH", reference == rust)
if reference != rust:
    print("\n".join(difflib.unified_diff(reference, rust, fromfile="reference", tofile="rust", lineterm="")))
    raise SystemExit(1)
print("\n".join(reference))
for name, path in (("reference", sys.argv[1]), ("rust", sys.argv[2])):
    text = Path(path).read_text(errors="replace")
    print(name, "found_smp=", "found SMP MP-table" in text,
          "disable_mps_warning=", "No APIC-table, disabling MPS" in text,
          "completion=", "FERRINUX-INIT: done, requesting orderly shutdown" in text,
          "panic=", "FERRINUX-PANIC-MODEL" in text or "Kernel panic" in text)
