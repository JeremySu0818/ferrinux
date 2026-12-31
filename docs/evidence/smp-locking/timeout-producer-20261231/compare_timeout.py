#!/usr/bin/env python3
"""Compare the timeout probe transcript and check reference-only observations."""
import difflib
import re
import sys
from pathlib import Path

START = b"SO-TIMEOUT:start"
DONE = b"SO-TIMEOUT:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"NEG_RCV=0", b"GET_NEG_RCV_SEC=0", b"GET_NEG_RCV_USEC=0",
    b"GET_NEG_RCV_RC=0", b"GET_NEG_RCV_LEN=16", b"NEG_SND=0",
    b"BAD_USEC=-33", b"BIG_USEC=-33", b"ZERO=0", b"POS=0",
    b"GET_POS_SEC=1", b"GET_POS_USEC=500000", b"HUGE=0",
    b"GET_HUGE_SEC=0", b"GET_HUGE_USEC=0", b"SHORT_SET=-22",
    b"BAD_SET=-14", b"NEG_LEN=-22", b"SHORT_GET_RC=0", b"SHORT_GET_LEN=8",
    b"ZERO_GET_RC=0", b"ZERO_GET_LEN=0", b"OVER_GET_RC=0", b"OVER_GET_LEN=16",
    b"BAD_GET=-14", b"BAD_GET_LEN=16", b"NEG_GET_LEN=-22",
    b"NEG_GET_LEN_VALUE=-1", b"NEW_NEG=0", b"GET_NEW_NEG_SEC=0",
    b"GET_NEW_NEG_USEC=0", b"NEW_POS=0", b"GET_NEW_POS_SEC=2",
    b"GET_NEW_POS_USEC=250000", b"CLOSE=0", DONE,
)
WARNING = b"sock_set_timeout: `init' (pid 1) tries to set negative timeout"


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
    if WARNING not in reference_data:
        problems.append("reference missing the negative-timeout log")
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
