#!/usr/bin/env python3
"""Compare the complete bounded NO_ENOBUFS probe transcript."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"NETLINK-NO-ENOBUFS:start"
DONE = b"NETLINK-NO-ENOBUFS:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"OPTION_INITIAL0", b"OPTION_INITIAL_VALUE=0", b"OPTION_INITIAL_LEN=4",
    b"SET_ONE0", b"ENABLED0", b"ENABLED_VALUE=1", b"ENABLED_LEN=4",
    b"SET_TWO0", b"NONZERO0", b"NONZERO_VALUE=1",
    b"SET_ZERO0", b"CLEARED0", b"CLEARED_VALUE=0",
    b"SET_NEGATIVE0", b"NEGATIVE0", b"NEGATIVE_VALUE=1",
    b"SET_SHORT0", b"SHORT_SET_RESULT0", b"SHORT_SET_RESULT_VALUE=0",
    b"SHORT_GET_RC-22", b"SHORT_GET_VALUE2863311530", b"SHORT_GET_LEN3",
    b"BAD_GET_PTR-14", b"BAD_GET_PTR_LEN4", b"NEGATIVE_LEN-22",
    b"NEGATIVE_LEN_VALUE-1",
    b"SUPPRESSED_RECV_FIRST_POSITIVE=1", b"SUPPRESSED_RECV_FIRST_ERROR=0",
    b"SUPPRESSED_ERROR_AFTER_RECV0", b"SUPPRESSED_ERROR_AFTER_RECV_VALUE=0",
    b"SUPPRESSED_ERROR_SECOND0", b"SUPPRESSED_ERROR_SECOND_VALUE=0",
    b"CONGESTED_FIRST0", b"CONGESTED_FIRST_VALUE=105",
    b"CONGESTED_CLEAR0", b"CONGESTED_CLEAR_VALUE=0",
    b"CONGESTED_REPEAT0", b"CONGESTED_REPEAT_VALUE=0",
    b"EMPTY_RECEIVE_POSITIVE=0", b"EMPTY_RECEIVE_ERROR=-11",
    b"CONGESTED_REARMED0", b"CONGESTED_REARMED_VALUE=105",
    b"TRANSITION_FIRST0", b"TRANSITION_FIRST_VALUE=105",
    b"TRANSITION_CLEAR0", b"TRANSITION_CLEAR_VALUE=0",
    b"TRANSITION_ENABLE0", b"TRANSITION_ENABLED0",
    b"TRANSITION_ENABLED_VALUE=0", b"TRANSITION_DISABLE0",
    b"TRANSITION_DISABLED0", b"TRANSITION_DISABLED_VALUE=105",
    DONE,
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
