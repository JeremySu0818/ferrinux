#!/usr/bin/env python3
import sys
from pathlib import Path

BEGIN = b"UNICAST_DATA_BEGIN"
END = b"UNICAST_DATA_END"


def payload(data):
    start = data.index(BEGIN) + len(BEGIN)
    if data[start:start + 2] == b"\r\n":
        start += 2
    elif data[start:start + 1] == b"\n":
        start += 1
    stop = data.index(END, start)
    result = data[start:stop]
    if result.endswith(b"\r\n"):
        result = result[:-2]
    elif result.endswith(b"\n"):
        result = result[:-1]
    return result


def main(reference_path, rust_path):
    ref = Path(reference_path).read_bytes()
    rust = Path(rust_path).read_bytes()
    ok = True
    required = (
        b"AUTOBIND_FIRST=0",
        b"AUTOBIND_SECOND=0",
        b"UNICAST_SEND=49",
        b"UNICAST_RECV=49",
        b"UNICAST_CLOSE=0",
        b"NETLINK-PROBE:done",
    )
    for needle in required:
        a = ref.count(needle) == 1
        b = rust.count(needle) == 1
        print(f"{needle.decode()}: reference={a} rust={b}")
        ok &= a and b
    for needle in (b"AUTOBIND_SECOND=-98", b"Kernel panic", b"trap invalid opcode"):
        a = needle in ref
        b = needle in rust
        print(f"forbidden {needle.decode()}: reference={a} rust={b}")
        ok &= not a and not b
    a = payload(ref)
    b = payload(rust)
    same = a == b
    print(f"raw_payload_match={same} reference_len={len(a)} rust_len={len(b)}")
    print(f"reference_seqnum_absent={b'SEQNUM=' not in a} rust_seqnum_absent={b'SEQNUM=' not in b}")
    ok &= same and b"SEQNUM=" not in a and b"SEQNUM=" not in b
    print("DIFF-PASS" if ok else "DIFF-FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare_autobind.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
