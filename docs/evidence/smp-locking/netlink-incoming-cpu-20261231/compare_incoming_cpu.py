#!/usr/bin/env python3
"""Compare the complete SO_INCOMING_CPU option probe transcript."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"SO-INCOMING-CPU:start"
DONE = b"SO-INCOMING-CPU:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"INITIAL_VALUE=-1", b"INITIAL_RC=0", b"INITIAL_LEN=4",
    b"ZERO_VALUE=0", b"THREE_VALUE=3", b"MINUS_ONE_VALUE=-1",
    b"MAX_VALUE=2147483647", b"MIN_VALUE=-2147483648", b"ONE_VALUE=1",
    b"SET_SHORT=-22", b"AFTER_SHORT_VALUE=1", b"SET_BAD_PTR=-14",
    b"AFTER_BAD_VALUE=1", b"SHORT_VALUE=2863267841", b"SHORT_RC=0",
    b"SHORT_LEN=2", b"GET_BAD_PTR=-14", b"GET_BAD_PTR_LEN=4",
    b"NEGATIVE_LEN=-22", b"NEGATIVE_LEN_VALUE=-1", b"CLOSE=0", DONE,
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
