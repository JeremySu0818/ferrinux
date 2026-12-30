#!/usr/bin/env python3
import sys
from pathlib import Path

def payload(data, begin, end):
    start = data.index(begin) + len(begin)
    if data[start:start + 2] == b"\r\n":
        start += 2
    elif data[start:start + 1] == b"\n":
        start += 1
    stop = data.index(end, start)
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
    for needle in (b"SOCKET2=4", b"SOCKET3=5", b"BIND2=0", b"BIND3=0",
                   b"UNICAST_SEND=49", b"UNICAST_RECV=49",
                   b"MULTICAST_RECV_B=49", b"MULTICAST_CLOSE=0",
                   b"UNICAST_CLOSE=0", b"NETLINK-PROBE:done"):
        a = needle in ref
        b = needle in rust
        print(f"{needle.decode()}: reference={a} rust={b}")
        ok &= a and b
    for begin, end in ((b"UNICAST_DATA_BEGIN", b"UNICAST_DATA_END"),
                       (b"MULTICAST_DATA_B_BEGIN", b"MULTICAST_DATA_B_END")):
        a = payload(ref, begin, end)
        b = payload(rust, begin, end)
        same = a == b
        print(f"{begin.decode()}: raw_payload_match={same} reference_len={len(a)} rust_len={len(b)}")
        print(f"  seqnum_absent reference={b'SEQNUM=' not in a} rust={b'SEQNUM=' not in b}")
        ok &= same and b"SEQNUM=" not in a and b"SEQNUM=" not in b
    print("DIFF-PASS" if ok else "DIFF-FAIL")
    return 0 if ok else 1

if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare_multicast.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
