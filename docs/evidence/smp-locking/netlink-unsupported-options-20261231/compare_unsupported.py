#!/usr/bin/env python3
"""Compare the complete SO_ZEROCOPY/SO_TXREHASH option probe transcript."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"SO-UNSUPPORTED:start"
DONE = b"SO-UNSUPPORTED:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"SOCKET=3",
    b"Z_INITIAL_VALUE=0", b"Z_INITIAL_RC=0", b"Z_INITIAL_LEN=4",
    b"T_INITIAL_RC=-95", b"T_INITIAL_LEN=4",
    b"SET_ZERO=-95", b"SET_ONE=-95", b"SET_MINUS=-95", b"SET_TWO=-95",
    b"SET_TZERO=-95", b"SET_TONE=-95", b"SET_TMINUS=-95", b"SET_TTWO=-95",
    b"Z_SHORT_SET=-22", b"T_SHORT_SET=-22",
    b"Z_SHORT_GET_RC=0", b"Z_SHORT_GET_LEN=2",
    b"T_SHORT_GET_RC=-95", b"T_SHORT_GET_LEN=2",
    b"Z_BAD_SET=-14", b"T_BAD_SET=-14",
    b"Z_BAD_GET=-14", b"Z_BAD_GET_LEN=4", b"T_BAD_GET=-95", b"T_BAD_GET_LEN=4",
    b"Z_BAD_LENGTH=-14", b"T_BAD_LENGTH=-14",
    b"Z_NEGATIVE=-22", b"Z_NEGATIVE_LEN=-1",
    b"T_NEGATIVE=-22", b"T_NEGATIVE_LEN=-1", b"CLOSE=0", DONE,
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
