#!/usr/bin/env python3
"""Compare the complete SO_SNDBUFFORCE probe transcript."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"SO-SNDBUFFORCE:start"
DONE = b"SO-SNDBUFFORCE:done"
LOG_RECORD = re.compile(rb"\[[^\]]+\] [^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"UID=0", b"SOCKET1=3", b"SOCKET2=4",
    b"INITIAL_SNDBUF_VALUE=212992", b"INITIAL_SNDBUF_RC=0", b"INITIAL_SNDBUF_LEN=4",
    b"ORDINARY_MAX_SET=0", b"ORDINARY_MAX_VALUE=8388608",
    b"ORDINARY_MAX_RC=0", b"ORDINARY_MAX_LEN=4",
    b"ROOT_ZERO_SET=0", b"ROOT_ZERO_VALUE=4608",
    b"ROOT_ONE_SET=0", b"ROOT_ONE_VALUE=4608",
    b"ROOT_SIXTYFOUR_SET=0", b"ROOT_SIXTYFOUR_VALUE=4608",
    b"ROOT_THOUSAND_SET=0", b"ROOT_THOUSAND_VALUE=4608",
    b"ROOT_NEG_SET=0", b"ROOT_NEG_VALUE=4608",
    b"ROOT_MAX_SET=0", b"ROOT_MAX_VALUE=2147483646",
    b"ROOT_FINAL_SET=0", b"ROOT_FINAL_VALUE=4608",
    b"DROP_UID=0", b"UID_AFTER=1000",
    b"USER_FORCE_THOUSAND=-1", b"AFTER_USER_THOUSAND_VALUE=4608",
    b"AFTER_USER_THOUSAND_RC=0", b"AFTER_USER_THOUSAND_LEN=4",
    b"USER_FORCE_NEG=-1", b"AFTER_USER_NEG_VALUE=4608",
    b"USER_FORCE_ZERO=-1", b"AFTER_USER_ZERO_VALUE=4608",
    b"OTHER_USER_FORCE=-1", b"OTHER_AFTER_DENIED_VALUE=212992",
    b"OTHER_AFTER_DENIED_RC=0", b"OTHER_AFTER_DENIED_LEN=4",
    b"SHORT_FORCE=-22", b"AFTER_SHORT_VALUE=4608",
    b"BAD_FORCE_PTR=-14", b"BAD_LEVEL_SET=-92",
    b"SHORT_SNDBUF_GET_RC=0", b"SHORT_SNDBUF_GET_LEN=2",
    b"ZERO_SNDBUF_GET_RC=0", b"ZERO_SNDBUF_GET_LEN=0",
    b"OVER_SNDBUF_GET_VALUE=4608", b"OVER_SNDBUF_GET_RC=0", b"OVER_SNDBUF_GET_LEN=4",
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
