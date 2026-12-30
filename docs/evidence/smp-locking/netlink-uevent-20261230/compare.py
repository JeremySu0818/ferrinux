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
        same_prefix = normalized(a) == normalized(b)
        print(f"message {index}: normalized_payload_match={same_prefix}")
        print(f"  reference_seq={a.group(1).decode()} rust_seq={b.group(1).decode()}")
        print(f"  reference_len={len(a.group(0))} rust_len={len(b.group(0))}")
        ok &= same_prefix
    for label, data, found in (("reference", ref_data, ref), ("rust", rust_data, rust_messages)):
        seqs = [int(m.group(1)) for m in found]
        increment = seqs[1] == seqs[0] + 1
        print(f"{label}: sequence_increment={increment} ({seqs[0]} -> {seqs[1]})")
        ok &= increment
    for needle in (b"SOCKET=3", b"BIND=0", b"SEND=49", b"SEND2=49",
                   b"SOURCE_FAMILY=16 SOURCE_PID=0 SOURCE_GROUPS=1"):
        present_ref = needle in ref_data
        present_rust = needle in rust_data
        print(f"{needle.decode()}: reference={present_ref} rust={present_rust}")
        ok &= present_ref and present_rust
    print("DIFF-PASS" if ok else "DIFF-FAIL")
    return 0 if ok else 1

if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare_netlink_uevent.py REFERENCE LOG RUST LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
