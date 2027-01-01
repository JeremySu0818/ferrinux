#!/usr/bin/env python3
"""Verify the raw setup-stage probe archive against its summary."""
from pathlib import Path
import hashlib
import json
import re
import sys
import tarfile

PHRASE = b"early console in setup code"
LINE = PHRASE + b"\r\n"


def observations(data):
    result = []
    start = 0
    while True:
        pos = data.find(PHRASE, start)
        if pos < 0:
            return result
        result.append(data[pos:pos + len(PHRASE) + 2].hex())
        start = pos + len(PHRASE)


def trace_prefix(data):
    lines = data.decode(errors="replace").splitlines()
    transmitted = bytearray()
    prefix = []
    for line in lines:
        prefix.append(line)
        match = re.search(r"serial_write \[0x00\] <- 0x([0-9a-fA-F]+)", line)
        if match:
            transmitted.append(int(match.group(1), 16))
            if transmitted.endswith(LINE):
                return prefix, True
    return prefix, False


def digest_lines(lines):
    return hashlib.sha256(("\n".join(lines) + "\n").encode()).hexdigest()


def main():
    archive = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(
        Path(__file__).with_name("raw-probes.tar.gz"))
    with tarfile.open(archive, "r:gz") as tar:
        def read(name):
            member = tar.getmember(name)
            return tar.extractfile(member).read()

        summary = json.loads(read("summary.json"))
        trace_matches = 0
        no_line = 0
        for name, expected in summary["cases"].items():
            actual = {}
            for side in ("reference", "candidate"):
                stem = f"{name}.{side}"
                data0 = read(stem + ".3f8.log")
                data1 = read(stem + ".2f8.log")
                prefix, found = trace_prefix(read(stem + ".trace"))
                actual[side] = {
                    "observations": [observations(data0), observations(data1)],
                    "trace_found": found,
                    "trace_events": len(prefix),
                    "trace_sha256": digest_lines(prefix),
                    "_prefix": prefix,
                }
            reference = actual["reference"]
            candidate = actual["candidate"]
            setup_match = reference["observations"] == candidate["observations"]
            if reference["trace_found"] and candidate["trace_found"]:
                trace_match = reference["_prefix"] == candidate["_prefix"]
            elif reference["trace_found"] or candidate["trace_found"]:
                trace_match = False
            else:
                trace_match = None
            for result in actual.values():
                result.pop("_prefix")
            assert setup_match == expected["setup_match"], name
            assert trace_match == expected["trace_match"], name
            for side in ("reference", "candidate"):
                for key in ("observations", "trace_found", "trace_events", "trace_sha256"):
                    assert actual[side][key] == expected[side][key], (name, side, key)
            assert setup_match, name
            assert trace_match is not False, name
            trace_matches += trace_match is True
            no_line += trace_match is None
    print(f"verified {len(summary['cases'])} cases; "
          f"{trace_matches} exact trace prefixes; {no_line} no-setup-line controls")
    return 0


if __name__ == "__main__":
    sys.exit(main())
