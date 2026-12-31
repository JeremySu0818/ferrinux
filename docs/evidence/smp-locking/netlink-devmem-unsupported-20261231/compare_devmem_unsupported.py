#!/usr/bin/env python3
"""Compare the SO_DEVMEM_LINEAR/SO_DEVMEM_DMABUF probe transcript."""
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"SO-DEVMEM-UNSUPPORTED:start"
DONE = b"SO-DEVMEM-UNSUPPORTED:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")
REQUIRED = (
    b"SOCKET=3", b"CONTROL_SET=0", b"LINEAR=-92", b"DMABUF=-92",
    b"SET_VALID=-92", b"SHORT_SET=-22", b"BAD_SET=-14", b"NEG_LEN=-22",
    b"BAD_LEVEL_GET=-92", b"BAD_LEVEL_SET=-92", b"UNKNOWN_GET=-92",
    b"UNKNOWN_SET=-92", b"CONTROL_FINAL=7", b"CLOSE=0", DONE,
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
    reference_data = read_bytes(reference_path)
    rust_data = read_bytes(rust_path)
    reference = transcript(reference_data)
    rust = transcript(rust_data)
    problems = []
    for name, text in (("reference", reference), ("rust", rust)):
        missing = [field.decode() for field in REQUIRED if field not in text]
        if missing:
            problems.append(f"{name} missing required fields: {', '.join(missing)}")
        if text.count(b"SHORT_SET=-22") != 2 or text.count(b"BAD_SET=-14") != 2:
            problems.append(f"{name} missing one option's short/fault case")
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
