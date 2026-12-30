#!/usr/bin/env python3
import re
import sys
from pathlib import Path

pattern = re.compile(rb"probe@devices/test\x00ACTION=change\x00SEQNUM=([0-9]+)\x00")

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

def normalized(match):
    raw = match.group(0)
    return raw[:match.start(1) - match.start(0)] + b"<n>\x00"

def main(reference_path, rust_path):
    ref = Path(reference_path).read_bytes()
    rust = Path(rust_path).read_bytes()
    ok = True
    for needle in (b"CONNECT=0", b"DISCONNECT=0", b"UNICAST_SEND=49",
                   b"UNICAST_RECV=49", b"DISCONNECTED_SEND=49",
                   b"UNICAST_CLOSE=0", b"NETLINK-PROBE:done"):
        a = needle in ref
        b = needle in rust
        print(f"{needle.decode()}: reference={a} rust={b}")
        ok &= a and b
    a = payload(ref, b"UNICAST_DATA_BEGIN", b"UNICAST_DATA_END")
    b = payload(rust, b"UNICAST_DATA_BEGIN", b"UNICAST_DATA_END")
    same = a == b
    print(f"connected_raw_payload_match={same}")
    ok &= same and b"SEQNUM=" not in a and b"SEQNUM=" not in b
    for label, data in (("reference", ref), ("rust", rust)):
        messages = list(pattern.finditer(data))
        if len(messages) != 3:
            raise SystemExit(f"{label}: expected three payloads, got {len(messages)}")
        seqs = [int(m.group(1)) for m in messages]
        increment = seqs[2] == seqs[1] + 1
        shape = normalized(messages[2]) == normalized(messages[0])
        print(f"{label}: sequences={seqs} disconnect_increment={increment} payload_shape={shape}")
        ok &= increment and shape
    for label, data in (("reference", ref), ("rust", rust)):
        value = payload(data, b"DISCONNECTED_DATA_BEGIN", b"DISCONNECTED_DATA_END")
        print(f"{label}: disconnected_payload_len={len(value)}")
    print("DIFF-PASS" if ok else "DIFF-FAIL")
    return 0 if ok else 1

if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare_disconnect.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
