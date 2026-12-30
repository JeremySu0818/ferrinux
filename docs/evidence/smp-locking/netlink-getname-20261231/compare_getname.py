#!/usr/bin/env python3
import difflib
import sys
from pathlib import Path

START = b"GETNAME-PROBE:start"
DONE = b"GETNAME-PROBE:done"


def transcript(data):
    start = data.index(START)
    end = data.index(DONE, start) + len(DONE)
    return data[start:end].replace(b"\r\n", b"\n")


def main(reference_path, rust_path):
    reference = transcript(Path(reference_path).read_bytes())
    rust = transcript(Path(rust_path).read_bytes())
    required = (
        b"SOCKET3",
        b"BIND0",
        b"LOCAL0",
        b"LOCAL_FAMILY=16 PID=100 GROUPS=1 LEN=12",
        b"PEER_UNCONNECTED0",
        b"PEER_UNCONNECTED_FAMILY=16 PID=0 GROUPS=0 LEN=12",
        b"CONNECT0",
        b"PEER_CONNECTED0",
        b"PEER_CONNECTED_FAMILY=16 PID=200 GROUPS=2 LEN=12",
        b"SHORT_RC0",
        b"SHORT_LEN12",
        b"SHORT_FAMILY16",
        b"SHORT_PAD0",
        b"SHORT_BYTE4170",
        b"SHORT_BYTE11170",
        b"NEGATIVE_RC-22",
        b"NEGATIVE_LEN-1",
        b"ZERO_RC0",
        b"ZERO_LEN12",
        b"BAD_FD_RC-9",
        DONE,
    )
    ok = True
    for needle in required:
        present = needle in reference and needle in rust
        print(f"{needle.decode()}: {present}")
        ok &= present
    for needle in (b"LOCAL-38", b"PEER_UNCONNECTED-38", b"PEER_CONNECTED-38",
                   b"SHORT_RC-38", b"NEGATIVE_RC-38", b"ZERO_RC-38", b"BAD_FD_RC-38"):
        absent = needle not in reference and needle not in rust
        print(f"forbidden {needle.decode()}: {absent}")
        ok &= absent
    same = reference == rust
    print(f"probe_transcript_match={same} reference_len={len(reference)} rust_len={len(rust)}")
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
        raise SystemExit("usage: compare_getname.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
