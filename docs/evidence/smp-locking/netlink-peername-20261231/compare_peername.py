#!/usr/bin/env python3
"""Compare the complete SO_PEERNAME option probe transcript."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"SO-PEERNAME:start"
DONE = b"SO-PEERNAME:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"INITIAL_FAMILY=16", b"INITIAL_PID=0", b"INITIAL_GROUPS=0",
    b"INITIAL_RC=0", b"INITIAL_LEN=12", b"SHORT_RC=0", b"SHORT_LEN=4",
    b"ZERO_RC=0", b"ZERO_LEN=0", b"OVERLONG_RC=-22", b"OVERLONG_LEN=13",
    b"NEGATIVE_RC=-22", b"NEGATIVE_LEN=-1", b"BAD_VALUE=-14",
    b"BAD_VALUE_LEN=4", b"BAD_LENGTH=-14", b"CONNECT=0",
    b"CONNECTED_FAMILY=16", b"CONNECTED_PID=123", b"CONNECTED_GROUPS=1",
    b"CONNECTED_RC=0", b"CONNECTED_LEN=12", b"CLOSE=0", DONE,
)


def read_bytes(path):
    path = Path(path)
    if path.suffix == ".gz":
        with gzip.open(path, "rb") as stream:
            return stream.read()
    return path.read_bytes()


def transcript(data):
    start = data.index(START)
    end = data.index(DONE, start) + len(DONE)
    section = LOG_RECORD.sub(b"", data[start:end])
    return section.replace(b"\r\n", b"\n").replace(b"\r", b"\n")


def main(reference_path, rust_path):
    reference = transcript(read_bytes(reference_path))
    rust = transcript(read_bytes(rust_path))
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
        raise SystemExit(f"usage: {sys.argv[0]} REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
