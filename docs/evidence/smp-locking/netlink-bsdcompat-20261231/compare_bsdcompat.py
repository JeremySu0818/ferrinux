#!/usr/bin/env python3
import difflib
import gzip
import re
import sys
from pathlib import Path

START = b"NETLINK-MISC:start"
DONE = b"NETLINK-MISC:done"
LOG_RECORD = re.compile(rb"\[\s*\d+\.\d+\]\s+[^\r\n]*(?:\r\n|\n|\r)")


def read_bytes(path):
    path = Path(path)
    if path.suffix == ".gz":
        with gzip.open(path, "rb") as stream:
            return stream.read()
    return path.read_bytes()


def transcript(data):
    start = data.index(START)
    end = data.index(DONE, start) + len(DONE)
    section = LOG_RECORD.sub(b"", data[start:end])
    return section.replace(b"\r\n", b"\n").replace(b"\r", b"\n")


def main(reference_path, rust_path):
    reference = transcript(read_bytes(reference_path))
    rust = transcript(read_bytes(rust_path))
    required = (
        b"SO_TYPE_RC=0",
        b"SO_TYPE_VALUE=3",
        b"SO_TYPE_LEN=4",
        b"SO_PROTOCOL_RC=0",
        b"SO_PROTOCOL_VALUE=15",
        b"SO_PROTOCOL_LEN=4",
        b"SO_DOMAIN_RC=0",
        b"SO_DOMAIN_VALUE=16",
        b"SO_DOMAIN_LEN=4",
        b"OOB_INITIAL_RC=0",
        b"OOB_INITIAL_VALUE=0",
        b"OOB_INITIAL_LEN=4",
        b"OOB_SET_RC=0",
        b"OOB_ENABLED_RC=0",
        b"OOB_ENABLED_VALUE=1",
        b"OOB_CLEAR_RC=0",
        b"OOB_CLEARED_VALUE=0",
        b"OOB_NONZERO_SET_RC=0",
        b"OOB_NONZERO_GET_RC=0",
        b"OOB_NONZERO_VALUE=1",
        b"OOB_SHORT_RC=-22",
        b"OOB_BAD_VALUE_RC=-14",
        b"REUSEADDR_INITIAL_RC=0",
        b"REUSEADDR_INITIAL_VALUE=0",
        b"REUSEADDR_INITIAL_LEN=4",
        b"REUSEADDR_SET_RC=0",
        b"REUSEADDR_ENABLED_VALUE=1",
        b"REUSEADDR_CLEARED_VALUE=0",
        b"REUSEADDR_NONZERO_SET_RC=0",
        b"REUSEADDR_NONZERO_VALUE=1",
        b"REUSEADDR_NEGATIVE_SET_RC=0",
        b"REUSEADDR_NEGATIVE_VALUE=1",
        b"REUSEADDR_SHORT_RC=-22",
        b"REUSEADDR_BAD_VALUE_RC=-14",
        b"REUSEADDR_AFTER_FAULT_VALUE=1",
        b"REUSEPORT_INITIAL_VALUE=0",
        b"REUSEPORT_SET_RC=-95",
        b"REUSEPORT_AFTER_SET_VALUE=0",
        b"REUSEPORT_NEGATIVE_RC=-95",
        b"REUSEPORT_CLEAR_RC=0",
        b"REUSEPORT_CLEARED_VALUE=0",
        b"REUSEPORT_SHORT_RC=-22",
        b"REUSEPORT_BAD_VALUE_RC=-14",
        b"REUSEPORT_AFTER_FAULT_VALUE=0",
        b"REUSEADDR_COLLISION_SET_RC=0",
        b"REUSEADDR_COLLISION_BIND=-98",
        b"REUSEADDR_COLLISION_CLOSE=0",
        b"LINGER_INITIAL_RC=0",
        b"LINGER_INITIAL_ONOFF=0",
        b"LINGER_INITIAL_TIME=0",
        b"LINGER_INITIAL_LEN=8",
        b"LINGER_SET_RC=0",
        b"LINGER_ENABLED_ONOFF=1",
        b"LINGER_ENABLED_TIME=5",
        b"LINGER_DISABLED_ONOFF=0",
        b"LINGER_DISABLED_TIME=5",
        b"LINGER_NEGATIVE_SET_RC=0",
        b"LINGER_NEGATIVE_ONOFF=1",
        b"LINGER_NEGATIVE_TIME=-1511828489",
        b"LINGER_SHORT3_RC=-22",
        b"LINGER_BAD3_RC=-22",
        b"LINGER_SHORT4_RC=-22",
        b"LINGER_BAD4_RC=-14",
        b"LINGER_SHORT7_RC=-22",
        b"LINGER_BAD8_RC=-14",
        b"LINGER_AFTER_FAULT_ONOFF=1",
        b"LINGER_AFTER_FAULT_TIME=-1511828489",
        b"LINGER_LONG_SET_RC=0",
        b"LINGER_LONG_VALUE_ONOFF=1",
        b"LINGER_LONG_VALUE_TIME=11",
        b"LINGER_SHORT_GET_RC=0",
        b"LINGER_SHORT_GET_ONOFF=-1442840575",
        b"LINGER_SHORT_GET_TIME=-1431655766",
        b"LINGER_SHORT_GET_LEN=3",
        b"LINGER_LONG_GET_ONOFF=1",
        b"LINGER_LONG_GET_TIME=11",
        b"LINGER_LONG_GET_LEN=8",
        b"LINGER_BAD_GET_RC=-14",
        b"LINGER_BAD_GET_LEN=8",
        b"BROADCAST_INITIAL_RC=0",
        b"BROADCAST_INITIAL_VALUE=0",
        b"BROADCAST_INITIAL_LEN=4",
        b"BROADCAST_SET_RC=0",
        b"BROADCAST_ENABLED_VALUE=1",
        b"BROADCAST_CLEARED_VALUE=0",
        b"BROADCAST_NONZERO_SET_RC=0",
        b"BROADCAST_NONZERO_VALUE=1",
        b"BROADCAST_NEGATIVE_SET_RC=0",
        b"BROADCAST_NEGATIVE_VALUE=1",
        b"BROADCAST_SHORT_RC=-22",
        b"BROADCAST_BAD_VALUE_RC=-14",
        b"BROADCAST_AFTER_FAULT_VALUE=1",
        b"KEEPALIVE_INITIAL_VALUE=0",
        b"KEEPALIVE_SET_RC=0",
        b"KEEPALIVE_ENABLED_VALUE=1",
        b"KEEPALIVE_CLEARED_VALUE=0",
        b"KEEPALIVE_NONZERO_SET_RC=0",
        b"KEEPALIVE_NONZERO_VALUE=1",
        b"KEEPALIVE_NEGATIVE_SET_RC=0",
        b"KEEPALIVE_NEGATIVE_VALUE=1",
        b"KEEPALIVE_SHORT_RC=-22",
        b"KEEPALIVE_BAD_VALUE_RC=-14",
        b"KEEPALIVE_AFTER_FAULT_VALUE=1",
        b"RCVLOWAT_INITIAL_RC=0",
        b"RCVLOWAT_INITIAL_VALUE=1",
        b"RCVLOWAT_INITIAL_LEN=4",
        b"SNDLOWAT_INITIAL_VALUE=1",
        b"RCVLOWAT_ZERO_SET_RC=0",
        b"RCVLOWAT_ZERO_VALUE=1",
        b"RCVLOWAT_SEVEN_SET_RC=0",
        b"RCVLOWAT_SEVEN_VALUE=7",
        b"RCVLOWAT_NEGATIVE_SET_RC=0",
        b"RCVLOWAT_NEGATIVE_VALUE=2147483647",
        b"RCVLOWAT_TWO_SET_RC=0",
        b"RCVLOWAT_TWO_VALUE=2",
        b"RCVLOWAT_SHORT_RC=-22",
        b"RCVLOWAT_BAD_VALUE_RC=-14",
        b"RCVLOWAT_AFTER_FAULT_VALUE=2",
        b"SNDLOWAT_SET_RC=-92",
        b"SNDLOWAT_ZERO_SET_RC=-92",
        b"SNDLOWAT_NEGATIVE_SET_RC=-92",
        b"SNDLOWAT_SHORT_RC=-22",
        b"SNDLOWAT_BAD_VALUE_RC=-14",
        b"SNDLOWAT_AFTER_FAULT_VALUE=1",
        b"NO_CHECK_INITIAL_RC=0",
        b"NO_CHECK_INITIAL_VALUE=0",
        b"NO_CHECK_INITIAL_LEN=4",
        b"NO_CHECK_SET_RC=0",
        b"NO_CHECK_ENABLED_VALUE=1",
        b"NO_CHECK_CLEARED_VALUE=0",
        b"NO_CHECK_NONZERO_SET_RC=0",
        b"NO_CHECK_NONZERO_VALUE=1",
        b"NO_CHECK_NEGATIVE_SET_RC=0",
        b"NO_CHECK_NEGATIVE_VALUE=1",
        b"NO_CHECK_SHORT_RC=-22",
        b"NO_CHECK_BAD_VALUE_RC=-14",
        b"NO_CHECK_AFTER_FAULT_VALUE=1",
        b"DONTROUTE_INITIAL_RC=0",
        b"DONTROUTE_INITIAL_VALUE=0",
        b"DONTROUTE_INITIAL_LEN=4",
        b"DONTROUTE_SET_RC=0",
        b"DONTROUTE_ENABLED_VALUE=1",
        b"DONTROUTE_CLEARED_VALUE=0",
        b"DONTROUTE_NONZERO_SET_RC=0",
        b"DONTROUTE_NONZERO_VALUE=1",
        b"DONTROUTE_NEGATIVE_SET_RC=0",
        b"DONTROUTE_NEGATIVE_VALUE=1",
        b"DONTROUTE_SHORT_RC=-22",
        b"DONTROUTE_BAD_VALUE_RC=-14",
        b"DONTROUTE_AFTER_FAULT_VALUE=1",
        b"BSDCOMPAT_INITIAL_RC=0",
        b"BSDCOMPAT_INITIAL_VALUE=0",
        b"BSDCOMPAT_INITIAL_LEN=4",
        b"BSDCOMPAT_ZERO_SET_RC=0",
        b"BSDCOMPAT_ZERO_RC=0",
        b"BSDCOMPAT_ZERO_VALUE=0",
        b"BSDCOMPAT_ZERO_LEN=4",
        b"BSDCOMPAT_ONE_SET_RC=0",
        b"BSDCOMPAT_ONE_VALUE=0",
        b"BSDCOMPAT_NONZERO_SET_RC=0",
        b"BSDCOMPAT_NONZERO_VALUE=0",
        b"BSDCOMPAT_NEGATIVE_SET_RC=0",
        b"BSDCOMPAT_NEGATIVE_VALUE=0",
        b"BSDCOMPAT_MIN_SET_RC=0",
        b"BSDCOMPAT_MIN_VALUE=0",
        b"BSDCOMPAT_MAX_SET_RC=0",
        b"BSDCOMPAT_MAX_VALUE=0",
        b"BSDCOMPAT_SHORT_RC=-22",
        b"BSDCOMPAT_BAD_VALUE_RC=-14",
        b"BSDCOMPAT_AFTER_FAULT_VALUE=0",
        b"BSDCOMPAT_SHORT_GET_RC=0",
        b"BSDCOMPAT_SHORT_GET_VALUE=-65536",
        b"BSDCOMPAT_SHORT_GET_LEN=2",
        b"BSDCOMPAT_BAD_LEN_RC=-14",
        b"LARGE_SEND=4096",
        b"LARGE_RECV=4096",
        b"LARGE_MATCH=1",
        b"SO_ERROR_RC=0",
        b"SO_ERROR_VALUE=0",
        b"SO_ERROR_LEN=4",
        b"SO_ERROR_NEGATIVE_RC=-22",
        b"SO_ERROR_NEGATIVE_LEN=-1",
        b"SO_ERROR_BAD_LEN_RC=-14",
        b"SO_ERROR_OVERFLOW_RC=0",
        b"SO_ERROR_OVERFLOW_VALUE=105",
        b"SO_ERROR_OVERFLOW_LEN=4",
        b"SO_ERROR_CLEARED_RC=0",
        b"SO_ERROR_CLEARED_VALUE=0",
        b"SO_ERROR_CLEARED_LEN=4",
        b"DRAIN_AFTER_CLEAR=1",
        b"SO_ERROR_SHORT_RC=0",
        b"SO_ERROR_SHORT_VALUE=168427625",
        b"SO_ERROR_SHORT_LEN=2",
        b"SO_ERROR_BAD_VALUE_RC=-14",
        b"SO_ERROR_BAD_VALUE_LEN=4",
        b"SO_ERROR_AFTER_FAULT_RC=0",
        b"SO_ERROR_AFTER_FAULT_VALUE=0",
        b"SO_ERROR_AFTER_FAULT_LEN=4",
        DONE,
    )
    ok = True
    for needle in required:
        present = needle in reference and needle in rust
        print(f"{needle.decode()}: {present}")
        ok &= present
    same = reference == rust
    print(f"misc_transcript_match={same} reference_len={len(reference)} rust_len={len(rust)}")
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
        raise SystemExit("usage: compare_misc.py REFERENCE_LOG RUST_LOG")
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
