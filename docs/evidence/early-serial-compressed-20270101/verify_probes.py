#!/usr/bin/env python3
"""Independently verify the compressed-stage raw probe archive."""
from pathlib import Path
import hashlib
import json
import re
import sys
import tarfile

SETUP_PHRASE = b"early console in setup code"
SETUP_LINE = SETUP_PHRASE + b"\r\n"
EXTRACT = b"early console in extract_kernel\r\n"
COMPRESSED_PHRASES = (b"No EFI environment detected.\r\n", EXTRACT)


def observations(data, phrases):
    matches = []
    for phrase in phrases:
        start = 0
        while True:
            pos = data.find(phrase, start)
            if pos < 0:
                break
            matches.append((pos, data[pos:pos + len(phrase)].hex()))
            start = pos + len(phrase)
    matches.sort()
    return [value for _, value in matches]


def setup_observations(data):
    result = []
    start = 0
    while True:
        pos = data.find(SETUP_PHRASE, start)
        if pos < 0:
            return result
        result.append(data[pos:pos + len(SETUP_PHRASE) + 2].hex())
        start = pos + len(SETUP_PHRASE)


def trace_prefix(data, needle):
    lines = data.decode(errors="replace").splitlines()
    transmitted = bytearray()
    prefix = []
    for line in lines:
        prefix.append(line)
        match = re.search(r"serial_write \[0x00\] <- 0x([0-9a-fA-F]+)", line)
        if match:
            transmitted.append(int(match.group(1), 16))
            if transmitted.endswith(needle):
                return prefix, True
    return prefix, False


def digest_lines(lines):
    return hashlib.sha256(("\n".join(lines) + "\n").encode()).hexdigest()


def main():
    archive = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(
        Path(__file__).with_name("raw-probes.tar.gz"))
    with tarfile.open(archive, "r:gz") as tar:
        def read(name):
            return tar.extractfile(tar.getmember(name)).read()

        summary = json.loads(read("summary.json"))
        exact_trace = 0
        silent = 0
        for name, expected in summary["cases"].items():
            actual = {}
            for side in ("reference", "candidate"):
                stem = f"{name}.{side}"
                data0 = read(stem + ".3f8.log")
                data1 = read(stem + ".2f8.log")
                setup_prefix, setup_found = trace_prefix(read(stem + ".trace"), SETUP_LINE)
                compressed_prefix, compressed_found = trace_prefix(
                    read(stem + ".trace"), EXTRACT)
                actual[side] = {
                    "observations": [setup_observations(data0), setup_observations(data1)],
                    "trace_found": setup_found,
                    "trace_events": len(setup_prefix),
                    "trace_sha256": digest_lines(setup_prefix),
                    "compressed_observations": [
                        observations(data0, COMPRESSED_PHRASES),
                        observations(data1, COMPRESSED_PHRASES),
                    ],
                    "compressed_trace_found": compressed_found,
                    "compressed_trace_events": len(compressed_prefix),
                    "compressed_trace_sha256": digest_lines(compressed_prefix),
                    "_compressed_prefix": compressed_prefix,
                }
            reference = actual["reference"]
            candidate = actual["candidate"]
            setup_match = reference["observations"] == candidate["observations"]
            compressed_match = (
                reference["compressed_observations"] == candidate["compressed_observations"]
            )
            if reference["compressed_trace_found"] and candidate["compressed_trace_found"]:
                trace_match = reference["_compressed_prefix"] == candidate["_compressed_prefix"]
            elif reference["compressed_trace_found"] or candidate["compressed_trace_found"]:
                trace_match = False
            else:
                trace_match = None
            for result in actual.values():
                result.pop("_compressed_prefix")
            assert setup_match == expected["setup_match"], name
            assert compressed_match == expected["compressed_match"], name
            assert trace_match == expected["trace_match"], name
            for side in ("reference", "candidate"):
                for key in (
                    "observations", "trace_found", "trace_events", "trace_sha256",
                    "compressed_observations", "compressed_trace_found",
                    "compressed_trace_events", "compressed_trace_sha256",
                ):
                    assert actual[side][key] == expected[side][key], (name, side, key)
            assert setup_match and compressed_match and trace_match is not False, name
            exact_trace += trace_match is True
            silent += trace_match is None
    print(f"verified {len(summary['cases'])} cases; "
          f"{exact_trace} exact compressed trace prefixes; {silent} silent controls")
    return 0


if __name__ == "__main__":
    sys.exit(main())
