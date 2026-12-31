#!/usr/bin/env python3
"""Strict bounded checks for the archived ABI-corrected targeted matrix."""
from pathlib import Path
import re
import tarfile

ROOT = Path(__file__).resolve().parent
ARCHIVE = ROOT / "raw-attempts" / "matrix-abi.tar.gz"
QUIET_PARSER = {0, 4, 5, 6, 7, 8, 9, 10, 11}
VERBOSE = {1, 2, 3}
COMPLETION = b"FERRINUX-INIT: done, requesting orderly shutdown"

with tarfile.open(ARCHIVE, "r:gz") as tar:
    def read(name):
        member = tar.getmember(f"matrix-abi/{name}")
        return tar.extractfile(member).read()

    for case in sorted(QUIET_PARSER | VERBOSE):
        for mode in ("nographic", "serial"):
            raws = {}
            for side in ("reference", "candidate"):
                stem = f"{case}-{mode}-{side}"
                meta = read(f"{stem}.meta").decode()
                match = re.search(r"^# qemu_exit=(\d+)$", meta, re.M)
                assert match and match.group(1) == "99", (case, mode, side, meta)
                raw = read(f"{stem}.raw.log")
                assert COMPLETION in raw, (case, mode, side, "missing completion")
                raws[side] = raw
            ref_setup = raws["reference"].count(b"early console in setup")
            cand_setup = raws["candidate"].count(b"early console in setup")
            assert ref_setup == cand_setup, (case, mode, ref_setup, cand_setup)
            if mode == "serial":
                assert ref_setup == cand_setup == 0, (case, "BIOS line on serial control")
            if case in QUIET_PARSER:
                ref_norm = read(f"{case}-{mode}-reference.normalized.log")
                cand_norm = read(f"{case}-{mode}-candidate.normalized.log")
                assert ref_norm == cand_norm, (case, mode, "normalized mismatch")

print("ABI-BOUNDED-PASS: all quiet/parser cases match in both modes; setup presence and completion match")
print("OPEN: verbose full-log parity and enabled early-serial output are not claimed")
