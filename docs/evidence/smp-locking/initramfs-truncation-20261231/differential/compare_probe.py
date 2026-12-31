#!/usr/bin/env python3
"""Compare only the deterministic initramfs truncation probe observations."""
from pathlib import Path
import difflib
import json
import sys

FIELDS = ("STAT_RC:", "SIZE:", "BLOCKS:", "OPEN_RC:", "READ_RC:", "READ_HEX:")


def observations(log: Path) -> list[str]:
    return [line for line in log.read_text().splitlines() if line.startswith(FIELDS)]


def main() -> int:
    if len(sys.argv) != 4:
        raise SystemExit("usage: compare_trunc_probe.py REFERENCE_LOG RUST_LOG OUTPUT_JSON")
    reference_path, rust_path, output_path = map(Path, sys.argv[1:])
    reference = observations(reference_path)
    rust = observations(rust_path)
    match = reference == rust
    result = {
        "reference_log": str(reference_path),
        "rust_log": str(rust_path),
        "match": match,
        "reference": reference,
        "rust": rust,
    }
    output_path.write_text(json.dumps(result, indent=2) + "\n")
    if not match:
        print("".join(difflib.unified_diff(reference, rust, fromfile="reference", tofile="rust", lineterm="")))
        return 1
    print(f"PROBE-DIFF-PASS {reference_path} == {rust_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
