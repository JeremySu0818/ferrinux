#!/usr/bin/env python3
"""Compare the complete SO_MARK probe transcript."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"SO-MARK:start"
DONE = b"SO-MARK:done"
LOG_RECORD = re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"UID=0", b"SOCKET1=3", b"SOCKET2=4",
    b"INIT_MARK_VALUE=0", b"INIT_MARK_RC=0", b"INIT_MARK_LEN=4",
    b"CONNECT=0", b"CONNECTED_PID=1234", b"CONNECTED_GROUPS=1",
    b"CONNECTED_RC=0", b"CONNECTED_LEN=12",
    b"ROOT_ZERO_SET=0", b"ROOT_ZERO_VALUE=0",
    b"ROOT_ONE_SET=0", b"ROOT_ONE_VALUE=1",
    b"ROOT_FORTYTWO_SET=0", b"ROOT_FORTYTWO_VALUE=42",
    b"ROOT_NEG_SET=0", b"ROOT_NEG_VALUE=-1",
    b"ROOT_MAX_SET=0", b"ROOT_MAX_VALUE=2147483647",
    b"AFTER_MARK_PID=1234", b"AFTER_MARK_GROUPS=1",
    b"ROOT_FORTYTWO_AGAIN=0", b"DROP_UID=0", b"UID_AFTER=1000",
    b"USER_MARK_SEVEN=-1", b"AFTER_USER_SEVEN_VALUE=42",
    b"AFTER_USER_SEVEN_RC=0", b"AFTER_USER_SEVEN_LEN=4",
    b"USER_MARK_NEG=-1", b"AFTER_USER_NEG_VALUE=42",
    b"USER_MARK_ZERO=-1", b"AFTER_USER_ZERO_VALUE=42",
    b"AFTER_DENIED_PID=1234", b"AFTER_DENIED_GROUPS=1",
    b"OTHER_USER_MARK=-1", b"OTHER_AFTER_DENIED_VALUE=0",
    b"OTHER_AFTER_DENIED_RC=0", b"OTHER_AFTER_DENIED_LEN=4",
    b"SHORT_MARK=-22", b"AFTER_SHORT_VALUE=42",
    b"BAD_MARK_PTR=-14", b"BAD_LEVEL_SET=-92",
    b"SHORT_MARK_GET_RC=0", b"SHORT_MARK_GET_LEN=2",
    b"ZERO_MARK_GET_RC=0", b"ZERO_MARK_GET_LEN=0",
    b"OVER_MARK_GET_VALUE=42", b"OVER_MARK_GET_RC=0", b"OVER_MARK_GET_LEN=4",
    b"CLOSE1=0", b"CLOSE2=0", DONE,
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
            problems.append(f"{name} missing {missing}")
    if reference != rust:
        print("".join(difflib.unified_diff(
            reference.decode(errors="replace").splitlines(True),
            rust.decode(errors="replace").splitlines(True),
            fromfile="reference", tofile="rust",
        )))
        return 1
    if problems:
        print("\n".join(problems))
        return 2
    print(f"DIFF-PASS; complete transcript {len(reference)} bytes per side")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
