#!/usr/bin/env python3
"""Compare the bounded no-init control-flow and panic observations."""
from pathlib import Path
import difflib
import json
import re
import sys

PREFIXES = (
    "Run /init as init process",
    "Run /sbin/init as init process",
    "Run /etc/init as init process",
    "Run /bin/init as init process",
    "Run /bin/sh as init process",
    "Failed to execute /init (error ",
    "Starting init: ",
    "/dev/root: Can't lookup blockdev",
    "VFS: Cannot open root device",
    "Kernel panic - not syncing:",
    "FERRINUX-PANIC-MODEL",
    "PF cr2=",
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
        raise SystemExit("usage: compare_noinit.py REFERENCE_LOG RUST_LOG OUTPUT_JSON")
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
    print(f"NOINIT-DIFF-PASS {reference_path} == {rust_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
