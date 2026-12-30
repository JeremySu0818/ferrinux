#!/usr/bin/env python3
import re
import sys
from pathlib import Path

pattern = re.compile(rb"probe@devices/test\x00ACTION=change\x00SEQNUM=([0-9]+)\x00")

def payloads(data):
    return list(pattern.finditer(data))

def normalized(match):
    raw = match.group(0)
    return raw[:match.start(1) - match.start(0)] + b"<n>\x00"

def main(reference_path, rust_path, mode):
    ref = Path(reference_path).read_bytes()
    rust = Path(rust_path).read_bytes()
    ref_messages = payloads(ref)
    rust_messages = payloads(rust)
    if len(ref_messages) != 3 or len(rust_messages) != 3:
        raise SystemExit(f"expected three payloads, got {len(ref_messages)} and {len(rust_messages)}")
    ok = True
    for label, data, messages in (("reference", ref, ref_messages), ("rust", rust, rust_messages)):
        for needle in (b"QUEUE_SEND=49/49", b"BAD_RECV_ADDR=-14", b"NETLINK-PROBE:done"):
            present = needle in data
            print(f"{label} {needle.decode()}: {present}")
            ok &= present
        seqs = [int(m.group(1)) for m in messages]
        expected_step = 1 if mode == "overflow" else 2
        relation = seqs[-1] == seqs[-2] + expected_step
        # The first two are the ordinary receives; the queued pair is the
        # next two sequence values.  The retry must select the first queued
        # message for overflow and the second for a copy-time fault.
        queued_base = seqs[1] + 1
        expected = queued_base if mode == "overflow" else queued_base + 1
        identity = seqs[-1] == expected
        print(f"{label}: sequences={seqs} mode={mode} retry_identity={identity}")
        ok &= relation and identity
        if len(messages) >= 3:
            same_shape = normalized(messages[-1]) == normalized(messages[0])
            print(f"{label}: retry_payload_shape={same_shape}")
            ok &= same_shape
    print("DIFF-PASS" if ok else "DIFF-FAIL")
    return 0 if ok else 1

if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[3] not in ("overflow", "copy"):
        raise SystemExit("usage: compare_fault.py REFERENCE RUST overflow|copy")
    raise SystemExit(main(sys.argv[1], sys.argv[2], sys.argv[3]))
