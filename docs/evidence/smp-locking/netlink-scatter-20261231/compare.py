#!/usr/bin/env python3
import re
import sys
from pathlib import Path

pattern = re.compile(rb"probe@devices/test\x00ACTION=change\x00SEQNUM=([0-9]+)\x00")

def messages(path):
    data = Path(path).read_bytes()
    found = list(pattern.finditer(data))
    if len(found) != 2:
        raise SystemExit(f"{path}: expected two payloads, found {len(found)}")
    return data, found

def normalized(match):
    raw = match.group(0)
    return raw[:match.start(1) - match.start(0)] + b"<n>\x00"

def main(reference, rust):
    ref_data, ref = messages(reference)
    rust_data, rust_messages = messages(rust)
    ok = True
    for index, (a, b) in enumerate(zip(ref, rust_messages), 1):
        same = normalized(a) == normalized(b)
        print(f"message {index}: normalized_payload_match={same}")
        print(f"  reference_seq={a.group(1).decode()} rust_seq={b.group(1).decode()}")
        print(f"  reference_len={len(a.group(0))} rust_len={len(b.group(0))}")
        ok &= same
    for label, data, found in (("reference", ref_data, ref), ("rust", rust_data, rust_messages)):
        seqs = [int(m.group(1)) for m in found]
        increment = seqs[1] == seqs[0] + 1
        print(f"{label}: sequence_increment={increment} ({seqs[0]} -> {seqs[1]})")
        ok &= increment
    required = (
        b"SOCKET=3", b"BIND=0", b"SEND=49", b"SEND2=49",
        b"SOURCE_FAMILY=16 SOURCE_PID=0 SOURCE_GROUPS=1",
        b"BAD_COUNT=-90", b"BAD_LEN=-22", b"BAD_ADDR=-14", b"ZERO=-61",
        b"LARGE_ALLOWED=212960", b"LARGE=-90", b"NETLINK-PROBE:done",
    )
    for needle in required:
        present_ref = needle in ref_data
        present_rust = needle in rust_data
        print(f"{needle.decode()}: reference={present_ref} rust={present_rust}")
        ok &= present_ref and present_rust
    for needle in (b"RECV=", b"RECV2="):
        ref_values = re.findall(re.escape(needle) + rb"([0-9]+)", ref_data)
        rust_values = re.findall(re.escape(needle) + rb"([0-9]+)", rust_data)
        positive = bool(ref_values and rust_values) and all(int(v) > 0 for v in ref_values + rust_values)
        print(f"{needle.decode()}positive: reference={ref_values} rust={rust_values} pass={positive}")
        ok &= positive
    print("DIFF-PASS" if ok else "DIFF-FAIL")
    return 0 if ok else 1

if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
