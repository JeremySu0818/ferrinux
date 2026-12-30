#!/usr/bin/env python3
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"NETLINK-LARGE:start"
DONE = b"NETLINK-LARGE:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")


def transcript(data):
    start = data.index(START)
    end = data.index(DONE, start) + len(DONE)
    section = LOG_RECORD.sub(b"", data[start:end])
    return section.replace(b"\r\n", b"\n").replace(b"\r", b"\n")


def read_bytes(path):
    path = Path(path)
    if path.suffix == ".gz":
        with gzip.open(path, "rb") as stream:
            return stream.read()
    return path.read_bytes()


def main(reference_path, rust_path):
    reference = transcript(read_bytes(reference_path))
    rust = transcript(read_bytes(rust_path))
    required = (
        b"LARGE_SEND=4096",
        b"LARGE_RECV=4096",
        b"LARGE_SOURCE_FAMILY=16",
        b"LARGE_SOURCE_PID=200",
        b"LARGE_SOURCE_GROUPS=0",
        b"LARGE_SOURCE_LEN=12",
        b"LARGE_FIRST=0",
        b"LARGE_LAST=79",
        b"LARGE_MATCH=1",
        DONE,
    )
    ok = True
    for needle in required:
        present = needle in reference and needle in rust
        print(f"{needle.decode()}: {present}")
        ok &= present
    same = reference == rust
    print(f"large_transcript_match={same} reference_len={len(reference)} rust_len={len(rust)}")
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
        raise SystemExit("usage: compare_large.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
