#!/usr/bin/env python3
"""Compare the complete NETLINK_LIST probe transcript without hiding differences."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"NETLINK-LIST:start"
DONE = b"NETLINK-LIST:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"INITIAL_RC=0",
    b"INITIAL_LEN=0",
    b"BIND_ZERO=0",
    b"ZERO_GROUP_BIND_RC=0",
    b"ZERO_GROUP_BIND_LEN=0",
    b"INVALID0=-22",
    b"AFTER_INVALID0_RC=0",
    b"AFTER_INVALID0_LEN=4",
    b"INVALID33=-22",
    b"AFTER_INVALID33_LEN=4",
    b"GROUPS13_RC=0",
    b"GROUPS13_VALUE=5",
    b"GROUPS13_LEN=4",
    b"GROUP3_VALUE=4",
    b"HIGHBIT_VALUE=2147483652",
    b"SHORT3_RC=0",
    b"SHORT3_VALUE=2863311530",
    b"SHORT3_LEN=4",
    b"ZERO_RC=0",
    b"ZERO_LEN=4",
    b"SHORT2_BAD_PTR_RC=0",
    b"SHORT2_BAD_PTR_LEN=4",
    b"BAD_PTR_RC=-14",
    b"BAD_PTR_VALUE=0",
    b"BAD_PTR_LEN=4",
    b"NEGATIVE_LEN_RC=-22",
    b"NEGATIVE_LEN_VALUE=-1",
    b"BAD_LEN_PTR_RC=-14",
    b"BIND=0",
    b"BOUND_RC=0",
    b"BOUND_VALUE=2147483652",
    b"BOUND_LEN=4",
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
            fromfile="reference",
            tofile="rust",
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
