#!/usr/bin/env python3
import sys
from pathlib import Path

BEGIN = b"PEER_DATA_BEGIN"
END = b"PEER_DATA_END"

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
    for needle in (b"PEER_CONNECT=0", b"PEER_SEND=-111", b"PEER_ALLOWED=49",
                   b"PEER_RECV=49", b"UNICAST_CLOSE=0", b"NETLINK-PROBE:done"):
        a = needle in ref
        b = needle in rust
        print(f"{needle.decode()}: reference={a} rust={b}")
        ok &= a and b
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
        raise SystemExit("usage: compare_peer.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
