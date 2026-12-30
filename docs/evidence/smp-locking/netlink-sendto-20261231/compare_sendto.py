#!/usr/bin/env python3
import difflib
import re
import sys
from pathlib import Path

START = b"SENDTO_RECEIVER_SOCKET="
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
        b"SENDTO_RECEIVER_SOCKET=4",
        b"SENDTO_RECEIVER_BIND=0",
        b"SENDTO_CONNECT=0",
        b"SENDTO_NULL_RC=49",
        b"SENDTO_NULL_RECV_POSITIVE=1",
        b"SENDTO_EXPLICIT_RC=49",
        b"SENDTO_EXPLICIT_RECV_POSITIVE=1",
        b"SENDTO_NULL_NEGATIVE_LEN_RC=49",
        b"SENDTO_NULL_NEGATIVE_RECV_POSITIVE=1",
        b"SENDTO_ZERO_ADDR_LEN_RC=49",
        b"SENDTO_ZERO_ADDR_LEN_RECV_POSITIVE=1",
        b"SENDTO_SHORT_ADDR_RC=-22",
        b"SENDTO_LONG_ADDR_RC=-22",
        b"SENDTO_BAD_BUFFER_BAD_FD=-9",
        b"SENDTO_BAD_FD=-9",
        b"SENDTO_ZERO_LEN=-61",
        b"SENDTO_BAD_DESTINATION=-14",
        DONE,
    )
    ok = True
    for needle in required:
        present = needle in reference and needle in rust
        print(f"{needle.decode()}: {present}")
        ok &= present
    same = reference == rust
    print(f"sendto_transcript_match={same} reference_len={len(reference)} rust_len={len(rust)}")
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
        raise SystemExit("usage: compare_sendto.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
