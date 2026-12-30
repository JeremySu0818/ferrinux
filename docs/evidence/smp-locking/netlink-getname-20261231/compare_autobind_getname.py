#!/usr/bin/env python3
import re
import sys
from pathlib import Path

NAME = re.compile(
    rb"AUTOBIND_(FIRST|SECOND)_NAME_RC=(-?\d+) FAMILY=(\d+) PID=(\d+) GROUPS=(\d+) LEN=(-?\d+)"
)
BEGIN = b"UNICAST_DATA_BEGIN"
END = b"UNICAST_DATA_END"


def signed32(value):
    return value - (1 << 32) if value & (1 << 31) else value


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


def names(data):
    result = {}
    for match in NAME.finditer(data):
        result[match.group(1)] = tuple(int(value) for value in match.groups()[1:])
    return result


def main(reference_path, rust_path):
    reference = Path(reference_path).read_bytes()
    rust = Path(rust_path).read_bytes()
    ok = True
    for needle in (b"AUTOBIND_FIRST=0", b"AUTOBIND_SECOND=0",
                   b"UNICAST_SEND=49", b"UNICAST_RECV=49", b"UNICAST_CLOSE=0",
                   b"NETLINK-PROBE:done"):
        present = needle in reference and needle in rust
        print(f"{needle.decode()}: {present}")
        ok &= present
    for label, data in (("reference", reference), ("rust", rust)):
        found = names(data)
        for which in (b"FIRST", b"SECOND"):
            values = found.get(which)
            valid = values is not None and values[0] == 0 and values[1] == 16 and values[3] == 0 and values[4] == 12
            print(f"{label} {which.decode()}_name_valid={valid} values={values}")
            ok &= valid
        if all(k in found for k in (b"FIRST", b"SECOND")):
            first = signed32(found[b"FIRST"][2])
            second = signed32(found[b"SECOND"][2])
            unique = first == 1 and second < 0 and second != first
            print(f"{label}_unique_negative_portids={unique} first={first} second={second}")
            ok &= unique
    a = payload(reference)
    b = payload(rust)
    same = a == b
    print(f"raw_payload_match={same} reference_len={len(a)} rust_len={len(b)}")
    ok &= same and b"SEQNUM=" not in a and b"SEQNUM=" not in b
    for data in (reference, rust):
        ok &= b"Kernel panic" not in data and b"trap invalid opcode" not in data
    print("DIFF-PASS" if ok else "DIFF-FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: compare_autobind_getname.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
