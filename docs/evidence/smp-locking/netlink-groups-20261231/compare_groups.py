#!/usr/bin/env python3
import sys
from pathlib import Path

BEGIN = b"UNICAST_DATA_BEGIN"
END = b"UNICAST_DATA_END"

def payload(data, begin=BEGIN, end=END):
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

def main(reference_path, rust_path, combined=False):
    ref = Path(reference_path).read_bytes()
    rust = Path(rust_path).read_bytes()
    ok = True
    expected_groups = b"1" if combined else b"2"
    required = [b"SOCKET3=5", b"BIND3=0", b"UNICAST_SEND=49",
                b"UNICAST_RECV=49 SOURCE_GROUPS=" + expected_groups,
                b"UNICAST_CLOSE=0", b"NETLINK-PROBE:done"]
    if combined:
        required += [b"MULTICAST_RECV_A=49"]
    for needle in required:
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
    if combined:
        a2 = payload(ref, b"MULTICAST_DATA_A_BEGIN", b"MULTICAST_DATA_A_END")
        b2 = payload(rust, b"MULTICAST_DATA_A_BEGIN", b"MULTICAST_DATA_A_END")
        same2 = a2 == b2
        print(f"multicast_raw_payload_match={same2} reference_len={len(a2)} rust_len={len(b2)}")
        ok &= same2 and b"SEQNUM=" not in a2 and b"SEQNUM=" not in b2
    print("DIFF-PASS" if ok else "DIFF-FAIL")
    return 0 if ok else 1

if __name__ == "__main__":
    if len(sys.argv) not in (3, 4) or (len(sys.argv) == 4 and sys.argv[3] != "combined"):
        raise SystemExit("usage: compare_groups.py REFERENCE_LOG RUST_LOG [combined]")
    raise SystemExit(main(sys.argv[1], sys.argv[2], len(sys.argv) == 4))
