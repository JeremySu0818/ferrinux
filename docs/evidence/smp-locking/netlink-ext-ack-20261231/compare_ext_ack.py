#!/usr/bin/env python3
"""Compare the complete EXT_ACK probe transcript without hiding differences."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"NETLINK-EXT-ACK:start"
DONE = b"NETLINK-EXT-ACK:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"INITIAL_RC=0", b"INITIAL_VALUE=0", b"INITIAL_LEN=4",
    b"SET_ONE=0", b"ENABLED_RC=0", b"ENABLED_VALUE=1", b"ENABLED_LEN=4",
    b"SET_TWO=0", b"NONZERO_VALUE=1", b"SET_ZERO=0", b"CLEARED_VALUE=0",
    b"SET_NEGATIVE=0", b"NEGATIVE_VALUE=1", b"SET_SHORT=0",
    b"SHORT_GET_RC=-22", b"SHORT_GET_LEN=3", b"BAD_GET_PTR=-14",
    b"BAD_GET_PTR_LEN=4", b"NEGATIVE_LEN=-22", b"NEGATIVE_LEN_VALUE=-1",
    b"SET_EXT_ERROR=0", b"SEND_EXT_ONLY=2040", b"EXT_ONLY_ACK_RC=2088",
    b"ACK_LENGTH=2088", b"ACK_FLAGS=512", b"ACK_ERROR=-22", b"ACK_SEQ=4660",
    b"ACK_CAPPED=0", b"ACK_TLVS=1", b"ORIGINAL_PAYLOAD_LEN=2024",
    b"ACK_HEADER_MATCH=1", b"TLV_OFFSET=2060", b"TLV_PRESENT=1",
    b"TLV_LEN=27", b"TLV_TYPE=1", b"TLV_STRING_MATCH=1",
    b"TLV_TYPE_EXPECTED=1", b"TLV_PAD=0", b"SET_BOTH_CAP=0",
    b"SEND_BOTH=2040", b"BOTH_ACK_RC=64", b"ACK_LENGTH=64",
    b"ACK_FLAGS=768", b"ACK_CAPPED=1", b"ACK_TLVS=1",
    b"ORIGINAL_PAYLOAD_LEN=0", b"TLV_OFFSET=36", b"TLV_PRESENT=1",
    b"TLV_LEN=27", b"TLV_TYPE=1", b"TLV_STRING_MATCH=1", b"TLV_PAD=0",
    b"CLEAR_EXT_ERROR=0", b"SEND_CAP_ONLY=2040", b"CAP_ONLY_ACK_RC=36",
    b"ACK_LENGTH=36", b"ACK_FLAGS=256", b"ACK_CAPPED=1", b"ACK_TLVS=0",
    b"ORIGINAL_PAYLOAD_LEN=0", b"TLV_OFFSET=36", b"TLV_PRESENT=0",
    b"CLEAR_BOTH_CAP=0", b"SET_EXT_UNALIGNED=0", b"SEND_UNALIGNED=2041",
    b"UNALIGNED_ACK_RC=2092", b"ACK_LENGTH=2092", b"ACK_FLAGS=512",
    b"ACK_CAPPED=0", b"ACK_TLVS=1", b"ORIGINAL_PAYLOAD_LEN=2025",
    b"TLV_OFFSET=2064", b"TLV_PRESENT=1", b"TLV_LEN=27", b"TLV_TYPE=1",
    b"TLV_STRING_MATCH=1", b"TLV_TYPE_EXPECTED=1", b"TLV_PAD=0",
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
