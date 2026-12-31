#!/usr/bin/env python3
"""Compare normalized init=/rdinit= control-flow observations."""
from pathlib import Path
import difflib
import json
import re
import sys

PREFIXES = (
    "Run ",
    "Failed to execute ",
    "Requested init ",
    "Starting init: ",
    "check access for rdinit=",
    "/dev/root:",
    "VFS: Cannot open root device",
    "Kernel panic - not syncing:",
    "FERRINUX-PANIC-MODEL",
)


def observations(path: Path) -> list[str]:
    result = []
    for raw in path.read_text(errors="replace").splitlines():
        line = re.sub(r"^\[[^]]*\]\s*", "", raw)
        if line.startswith(PREFIXES):
            result.append(line)
    return result


def main() -> int:
    if len(sys.argv) != 4:
        raise SystemExit("usage: compare_init_options.py REFERENCE_LOG RUST_LOG OUTPUT_JSON")
    reference_path, rust_path, output_path = map(Path, sys.argv[1:])
    reference = observations(reference_path)
    rust = observations(rust_path)
    match = reference == rust and not any(
        line.startswith(("FERRINUX-PANIC-MODEL", "PF cr2=")) for line in rust
    )
    result = {
        "reference_log": str(reference_path),
        "rust_log": str(rust_path),
        "match": match,
        "reference": reference,
        "rust": rust,
    }
    output_path.write_text(json.dumps(result, indent=2) + "\n")
    if not match:
        print("\n".join(difflib.unified_diff(reference, rust, fromfile="reference", tofile="rust", lineterm="")))
        return 1
    print(f"INIT-OPTIONS-DIFF-PASS {reference_path} == {rust_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
