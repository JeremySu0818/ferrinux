#!/usr/bin/env python3
"""Compare the priority/debug probe transcript and required observations."""
import difflib
import re
import sys
from pathlib import Path

START = b"SO-PRIORITY-DEBUG:start"
DONE = b"SO-PRIORITY-DEBUG:done"
LOG_RECORD = re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"UID=0", b"GID=0", b"EUID=0", b"EGID=0",
    b"INITIAL_PRIORITY_VALUE=0", b"INITIAL_DEBUG_VALUE=0",
    b"AFTER_PRIORITY_VALUE=6", b"AFTER_PRIORITY_VALUE=7",
    b"AFTER_PRIORITY_VALUE=-1", b"AFTER_DEBUG_VALUE=1",
    b"AFTER_CLEAR_VALUE=0", b"SET_SHORT=-22", b"SET_BAD_PTR=-14",
    b"NEG_LEN=-22", b"SHORT_GET_RC=0", b"SHORT_GET_LEN=2",
    b"ZERO_GET_RC=0", b"ZERO_GET_LEN=0", b"OVER_GET_RC=0",
    b"OVER_GET_LEN=4", b"BAD_GET=-14", b"BAD_GET_LEN=4",
    b"NEG_GET_LEN=-22", b"NEG_GET_LEN_VALUE=-1", b"CLOSE=0", DONE,
)


def transcript(data):
    start = data.index(START)
    end = data.index(DONE, start) + len(DONE)
    section = LOG_RECORD.sub(b"", data[start:end])
    return section.replace(b"\r\n", b"\n").replace(b"\r", b"\n")


def main(reference_path, rust_path):
    reference_data = Path(reference_path).read_bytes()
    rust_data = Path(rust_path).read_bytes()
    reference = transcript(reference_data)
    rust = transcript(rust_data)
    problems = []
    for name, text in (("reference", reference), ("rust", rust)):
        missing = [field.decode() for field in REQUIRED if field not in text]
        if missing:
            problems.append(f"{name} missing required fields: {', '.join(missing)}")
    if problems:
        print("\n".join(problems))
    if reference != rust:
        print("".join(difflib.unified_diff(
            reference.decode("utf-8", "replace").splitlines(True),
            rust.decode("utf-8", "replace").splitlines(True),
            fromfile="reference", tofile="rust",
        )))
        return 1
    if problems:
        return 2
    print(f"DIFF-PASS; complete transcript {len(reference)} bytes per side")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
