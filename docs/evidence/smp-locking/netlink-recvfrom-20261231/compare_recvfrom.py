#!/usr/bin/env python3
import difflib
import re
import sys
from pathlib import Path

START = b"RECVFROM_NORMAL_QUEUE="
DONE = b"NETLINK-PROBE:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")


def transcript(data):
    start = data.index(START)
    end = data.index(DONE, start) + len(DONE)
    section = LOG_RECORD.sub(b"", data[start:end])
    return section.replace(b"\r\n", b"\n").replace(b"\r", b"\n")


def main(reference_path, rust_path):
    reference = transcript(Path(reference_path).read_bytes())
    rust = transcript(Path(rust_path).read_bytes())
    required = (
        b"RECVFROM_NORMAL_QUEUE=49",
        b"RECVFROM_NORMAL_RC=49",
        b"RECVFROM_NORMAL_FAMILY=16",
        b"RECVFROM_NORMAL_PID=1",
        b"RECVFROM_NORMAL_GROUPS=0",
        b"RECVFROM_NORMAL_LEN=12",
        b"RECVFROM_SHORT_QUEUE=49",
        b"RECVFROM_SHORT_RC=49",
        b"RECVFROM_SHORT_LEN=12",
        b"RECVFROM_SHORT_BYTE0=16",
        b"RECVFROM_SHORT_BYTE1=0",
        b"RECVFROM_SHORT_BYTE4=170",
        b"RECVFROM_SHORT_BYTE11=170",
        b"RECVFROM_ZERO_ADDR_QUEUE=49",
        b"RECVFROM_ZERO_ADDR_RC=49",
        b"RECVFROM_ZERO_ADDR_LEN=12",
        b"RECVFROM_ZERO_ADDR_BYTE0=170",
        b"RECVFROM_ZERO_ADDR_BYTE11=170",
        b"RECVFROM_NULL_NEGATIVE_QUEUE=49",
        b"RECVFROM_NULL_NEGATIVE_RC=49",
        b"RECVFROM_NEGATIVE_QUEUE=49",
        b"RECVFROM_NEGATIVE_RC=-22",
        b"RECVFROM_NEGATIVE_NEXT_RC=-11",
        b"RECVFROM_BAD_ADDR_LEN_QUEUE=49",
        b"RECVFROM_BAD_ADDR_LEN_RC=-14",
        b"RECVFROM_BAD_ADDR_LEN_NEXT_RC=-11",
        b"RECVFROM_BAD_BUFFER_QUEUE=49",
        b"RECVFROM_BAD_BUFFER_RC=-14",
        b"RECVFROM_BAD_BUFFER_NEXT_RC=-11",
        b"RECVFROM_BAD_FD_RC=-9",
        b"RECVFROM_TRUNC_QUEUE=49",
        b"RECVFROM_TRUNC_RC=49",
        b"RECVFROM_TRUNC_LEN=12",
        b"RECVFROM_TRUNC_PID=1",
        b"RECVFROM_TRUNC_BYTE0=49",
        b"RECVFROM_TRUNC_BYTE1=0",
        DONE,
    )
    ok = True
    for needle in required:
        present = needle in reference and needle in rust
        print(f"{needle.decode()}: {present}")
        ok &= present
    same = reference == rust
    print(f"recvfrom_transcript_match={same} reference_len={len(reference)} rust_len={len(rust)}")
    if not same:
        diff = difflib.unified_diff(
            reference.decode("utf-8", "replace").splitlines(),
            rust.decode("utf-8", "replace").splitlines(),
            fromfile="reference",
            tofile="rust",
            lineterm="",
        )
        print("\n".join(diff))
    ok &= same
    print("DIFF-PASS" if ok else "DIFF-FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare_recvfrom.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
