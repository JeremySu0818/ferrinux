#!/usr/bin/env python3
"""Compressed-stage early-serial differential using the shared case matrix.

The setup probe supplies the cases and raw QEMU runs. This wrapper additionally
compares the compressed `No EFI`/`extract_kernel` observations and the UART
trace prefix through `early console in extract_kernel`. Later decompression
messages and payload behavior are deliberately outside the comparison.
"""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import hashlib
import importlib.util
import json
import re
import sys

ROOT = Path(__file__).resolve().parents[3]
SETUP_PROBE = ROOT / "docs/evidence/early-serial-setup-20270101/probe.py"
SPEC = importlib.util.spec_from_file_location("setup_early_serial_probe", SETUP_PROBE)
BASE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BASE)

EXTRACT = b"early console in extract_kernel\r\n"
PHRASES = (b"No EFI environment detected.\r\n", EXTRACT)
CASES = BASE.CASES + [
    ("default-debug", "console=ttyS0 panic=-1 debug quiet"),
    ("default-quiet", "console=ttyS0 panic=-1"),
]


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def observations(data):
    matches = []
    for phrase in PHRASES:
        start = 0
        while True:
            pos = data.find(phrase, start)
            if pos < 0:
                break
            matches.append((pos, data[pos:pos + len(phrase)].hex()))
            start = pos + len(phrase)
    matches.sort()
    return [value for _, value in matches]


def trace_prefix(path):
    if not path.exists():
        return [], False
    lines = path.read_text(errors="replace").splitlines()
    transmitted = bytearray()
    prefix = []
    for line in lines:
        prefix.append(line)
        match = re.search(r"serial_write \[0x00\] <- 0x([0-9a-fA-F]+)", line)
        if match:
            transmitted.append(int(match.group(1), 16))
            if transmitted.endswith(EXTRACT):
                return prefix, True
    return prefix, False


def digest_lines(lines):
    return hashlib.sha256(("\n".join(lines) + "\n").encode()).hexdigest()


def run_case(case, out):
    name = case[0]
    results = {}
    for side, kernel in (("reference", BASE.REFERENCE), ("candidate", BASE.CANDIDATE)):
        raw = BASE.run_one(case, side, kernel, out)
        raw.pop("_prefix", None)
        data0 = (out / f"{name}.{side}.3f8.log").read_bytes()
        data1 = (out / f"{name}.{side}.2f8.log").read_bytes()
        prefix, found = trace_prefix(out / f"{name}.{side}.trace")
        results[side] = {
            **raw,
            "compressed_observations": [observations(data0), observations(data1)],
            "compressed_trace_found": found,
            "compressed_trace_events": len(prefix),
            "compressed_trace_sha256": digest_lines(prefix),
            "_compressed_prefix": prefix,
        }
    reference = results["reference"]
    candidate = results["candidate"]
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
    for result in results.values():
        result.pop("_compressed_prefix")
    return {
        "append": case[1],
        "reference": reference,
        "candidate": candidate,
        "setup_match": setup_match,
        "compressed_match": compressed_match,
        "trace_match": trace_match,
    }


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(
        "/tmp/opencode/early-serial-compressed-probes")
    out.mkdir(parents=True, exist_ok=True)
    summary = {
        "pin": "d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5",
        "candidate": str(BASE.CANDIDATE), "candidate_sha256": sha256(BASE.CANDIDATE),
        "reference": str(BASE.REFERENCE), "reference_sha256": sha256(BASE.REFERENCE),
        "initramfs_sha256": sha256(BASE.INITRAMFS), "qemu_sha256": sha256(BASE.QEMU),
        "cases": {},
    }
    failed = False
    with ThreadPoolExecutor(max_workers=6) as executor:
        futures = [executor.submit(run_case, case, out) for case in CASES]
        for case, future in zip(CASES, futures):
            result = future.result()
            summary["cases"][case[0]] = result
            failed |= (
                not result["setup_match"]
                or not result["compressed_match"]
                or result["trace_match"] is False
            )
            print(case[0], "setup", result["setup_match"],
                  "compressed", result["compressed_match"],
                  "trace", result["trace_match"], flush=True)
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print("cases", len(CASES), "failed", failed)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
