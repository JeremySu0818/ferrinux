#!/usr/bin/env python3
"""Bounded setup-stage early-serial differential probe.

The guest payload is not part of the comparison.  Each case records both UART
logs and the QEMU serial trace prefix through the first setup line.  A timeout
after that line is retained as a downstream result, not hidden or treated as a
setup-parser failure.
"""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import hashlib
import json
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
REF = ROOT.parent / "ferrinux-ref"
QEMU = REF / "qemu-11.1.4/usr/bin/qemu-system-x86_64"
REFERENCE = REF / "builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage"
CANDIDATE = ROOT / "dist/ferrinux-mb1-x86_64.bin"
INITRAMFS = REF / "initramfs-test.cpio.gz"
PHRASE = b"early console in setup code"
LINE = PHRASE + b"\r\n"

EARLY_VALUES = [
    "serial,ttyS0,115200", "serial,ttyS1,115200", "serial,0x2f8,115200",
    "serial,0X2f8,115200", "serial,0x0,115200", "serial,ttyS0,abc",
    "serial,ttyS0,0x10000", "serial,ttyS0,4294967296",
    "serial,ttyS0,4294967297", "serial,ttyS0,18446744073709551615",
    "serial,ttyS0,18446744073709551616", "serial,ttyS0,18446744073709551617",
    "serial,ttyS0,123456789012345678901234567890123456789",
    "serial,ttyS0,115200 junk",
    "serial,0x100000000,115200",
]
CONSOLE_CASES = [
    ("explicit0", "console=uart8250,io,0x3f8,115200 debug quiet"),
    ("explicit-alias", "console=uart,io,0x3f8,115200 debug quiet"),
    ("explicit1", "console=uart8250,io,0x2f8,115200 debug quiet"),
    ("probe", "console=uart8250,io,0x3f8 debug quiet"),
    ("zero-baud", "console=uart8250,io,0x3f8,0 debug quiet"),
    ("bad-baud", "console=uart8250,io,0x3f8,abc debug quiet"),
    ("empty-baud", "console=uart8250,io,0x3f8, debug quiet"),
    ("options-tail", "console=uart8250,io,0x3f8,115200n8 debug quiet"),
    ("uppercase-port", "console=uart8250,io,0X2f8,115200 debug quiet"),
    ("zero-port", "console=uart8250,io,0x0,115200 debug quiet"),
    ("repeat-last-tty", "console=uart8250,io,0x3f8,115200 console=ttyS0 debug quiet"),
    ("repeat-last-uart", "console=ttyS0 console=uart8250,io,0x3f8,115200 debug quiet"),
    ("early-priority", "earlyprintk=serial,ttyS1,115200 console=uart8250,io,0x3f8,115200 debug quiet"),
    ("truncated-value", "console=uart8250,io,0x3f8,123456789012345678901234567890123456789 debug quiet"),
    ("embedded-space", "console=uart8250,io,0x3f8,115200 junk debug quiet"),
    ("leading-tab", "\tconsole=uart8250,io,0x3f8,115200 debug quiet"),
    ("space-before-equals", "console =uart8250,io,0x3f8,115200 debug quiet"),
]
BOOL_VARIANTS = [
    ("debug-first", "debug quiet"), ("debug-only", "debug"),
    ("quiet-first", "quiet debug"), ("debug-equals", "debug=1"),
    ("debug-equals-quiet", "debug=1 quiet"), ("quiet-only", "quiet"),
    ("short-d", "d debug quiet"), ("short-de", "de debug quiet"),
    ("short-debu", "debu debug quiet"), ("debugger", "debugger debug quiet"),
    ("equals-then-debug", "debug=1 debug quiet"), ("other-first", "x debug quiet"),
    ("debug-tab", "debug\tquiet"), ("debug-space", "debug quiet"),
    ("leading-space", "  debug quiet"), ("debug-newline", "debug\nquiet"),
]
CASES = [(f"early-{i:02d}", f"earlyprintk={value} debug quiet")
         for i, value in enumerate(EARLY_VALUES)]
CASES += CONSOLE_CASES
CASES += [(f"bool-{name}", append + " earlyprintk=serial,ttyS0,115200")
          for name, append in BOOL_VARIANTS]


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def observations(data):
    result = []
    start = 0
    while True:
        pos = data.find(PHRASE, start)
        if pos < 0:
            return result
        result.append(data[pos:pos + len(PHRASE) + 2].hex())
        start = pos + len(PHRASE)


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
            if transmitted.endswith(LINE):
                return prefix, True
    return prefix, False


def digest_lines(lines):
    return hashlib.sha256(("\n".join(lines) + "\n").encode()).hexdigest()


def run_one(case, side, kernel, out):
    name, append = case
    log0 = out / f"{name}.{side}.3f8.log"
    log1 = out / f"{name}.{side}.2f8.log"
    trace = out / f"{name}.{side}.trace"
    stdout = out / f"{name}.{side}.stdout"
    command = [
        "timeout", "--signal=TERM", "4", str(QEMU),
        "-machine", "q35", "-cpu", "qemu64", "-m", "256", "-smp", "4",
        "-kernel", str(kernel), "-initrd", str(INITRAMFS), "-append", append,
        "-device", "isa-debug-exit,iobase=0x501,iosize=0x04",
        "-display", "none", "-serial", f"file:{log0}",
        "-chardev", f"file,id=char1,path={log1}",
        "-device", f"isa-serial,index=1,iobase=0x2f8,chardev=char1",
        "-trace", f"serial_*,file={trace}", "-no-reboot",
    ]
    with stdout.open("wb") as stream:
        result = subprocess.run(command, cwd=ROOT, stdout=stream,
                                stderr=subprocess.STDOUT)
    data0 = log0.read_bytes() if log0.exists() else b""
    data1 = log1.read_bytes() if log1.exists() else b""
    prefix, found = trace_prefix(trace)
    return {
        "exit": result.returncode,
        "observations": [observations(data0), observations(data1)],
        "trace_found": found,
        "trace_events": len(prefix),
        "trace_sha256": digest_lines(prefix),
        "_prefix": prefix,
    }


def run_case(case, out):
    reference = run_one(case, "reference", REFERENCE, out)
    candidate = run_one(case, "candidate", CANDIDATE, out)
    setup_match = reference["observations"] == candidate["observations"]
    if reference["trace_found"] and candidate["trace_found"]:
        trace_match = reference["_prefix"] == candidate["_prefix"]
    elif reference["trace_found"] or candidate["trace_found"]:
        trace_match = False
    else:
        trace_match = None
    for result in (reference, candidate):
        result.pop("_prefix")
    return {
        "append": case[1],
        "reference": reference,
        "candidate": candidate,
        "setup_match": setup_match,
        "trace_match": trace_match,
    }


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(
        "/tmp/opencode/early-serial-final-probes")
    out.mkdir(parents=True, exist_ok=True)
    summary = {
        "pin": "d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5",
        "candidate": str(CANDIDATE), "candidate_sha256": sha256(CANDIDATE),
        "reference": str(REFERENCE), "reference_sha256": sha256(REFERENCE),
        "initramfs_sha256": sha256(INITRAMFS), "qemu_sha256": sha256(QEMU),
        "cases": {},
    }
    failed = False
    with ThreadPoolExecutor(max_workers=6) as executor:
        futures = [executor.submit(run_case, case, out) for case in CASES]
        for case, future in zip(CASES, futures):
            result = future.result()
            summary["cases"][case[0]] = result
            failed |= not result["setup_match"] or result["trace_match"] is False
            print(case[0], "setup", result["setup_match"],
                  "trace", result["trace_match"], flush=True)
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print("cases", len(CASES), "failed", failed)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
