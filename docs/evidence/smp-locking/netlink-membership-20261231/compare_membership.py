#!/usr/bin/env python3
import difflib
import re
import sys
from pathlib import Path

START = b"MEMBER_CLOSE_OLD="
DONE = b"NETLINK-PROBE:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")


def membership_transcript(data):
    start = data.index(START)
    end = data.index(DONE, start) + len(DONE)
    section = data[start:end]
    section = LOG_RECORD.sub(b"", section)
    return section.replace(b"\r\n", b"\n").replace(b"\r", b"\n")


def main(reference_path, rust_path):
    reference = membership_transcript(Path(reference_path).read_bytes())
    rust = membership_transcript(Path(rust_path).read_bytes())
    required = (
        b"MEMBER_CLOSE_OLD=0",
        b"MEMBER_SOCKET=4",
        b"MEMBER_UNBOUND_ADD=0",
        b"MEMBER_UNBOUND_NAME_RC=0",
        b"MEMBER_UNBOUND_GROUPS=1",
        b"MEMBER_BIND=0",
        b"MEMBER_BOUND_NAME_RC=0",
        b"MEMBER_BOUND_GROUPS=0",
        b"MEMBER_ADD=0",
        b"MEMBER_ADD_AGAIN=0",
        b"MEMBER_ADD_NAME_RC=0",
        b"MEMBER_ADD_GROUPS=1",
        b"MEMBER_ADD_SEND=49",
        b"MEMBER_ADD_RECV_POSITIVE=1",
        b"MEMBER_DROP=0",
        b"MEMBER_DROP_AGAIN=0",
        b"MEMBER_DROP_NAME_RC=0",
        b"MEMBER_DROP_GROUPS=0",
        b"MEMBER_DROP_SEND=49",
        b"MEMBER_DROP_RECV=-11",
        b"MEMBER_READD=0",
        b"MEMBER_READD_SEND=49",
        b"MEMBER_READD_RECV_POSITIVE=1",
        b"MEMBER_GROUP0=-22",
        b"MEMBER_GROUP2=0",
        b"MEMBER_BAD_LEVEL=-92",
        b"MEMBER_SHORT=-22",
        b"MEMBER_NEGATIVE=-22",
        b"MEMBER_BAD_PTR=-14",
        b"MEMBER_BAD_FD=-9",
        b"MEMBER_BAD_LEVEL_BAD_PTR=-92",
        b"MEMBER_BAD_OPTNAME_BAD_PTR=-14",
        b"MEMBER_REBIND_GROUP2=0",
        b"MEMBER_REBIND_NAME_RC=0",
        b"MEMBER_REBIND_GROUPS=2",
        b"MEMBER_GROUP2_SEND=49",
        b"MEMBER_GROUP2_RECV_POSITIVE=1",
        DONE,
    )
    ok = True
    for needle in required:
        present = needle in reference and needle in rust
        print(f"{needle.decode()}: {present}")
        ok &= present
    same = reference == rust
    print(f"membership_transcript_match={same} reference_len={len(reference)} rust_len={len(rust)}")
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
        raise SystemExit("usage: compare_membership.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
