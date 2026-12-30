#!/usr/bin/env python3
"""Validate a completed Ferrinux Q35 matrix without hiding retries or gaps."""
import re
import sys
from pathlib import Path


def main(root: Path, expected_image: str) -> int:
    problems = []
    comparisons = sorted(root.glob("cmp-*.txt"))
    if len(comparisons) != 20:
        problems.append(f"expected 20 comparisons, found {len(comparisons)}")
    for path in comparisons:
        text = path.read_text(errors="replace")
        if "DIFF-PASS" not in text:
            problems.append(f"{path.name}: missing DIFF-PASS")

    attempts_path = root / "attempts.txt"
    attempts = attempts_path.read_text(errors="replace").splitlines() if attempts_path.exists() else []
    final = [line for line in attempts if "final=reached-model" in line]
    if len(final) != 8:
        problems.append(f"expected 8 reached-model attempts, found {len(final)}")
    retries = [line for line in attempts if not line.endswith("attempts=1 final=reached-model")]

    logs = sorted((root / "logs").glob("*.log"))
    if len(logs) != 8:
        problems.append(f"expected 8 final logs, found {len(logs)}")
    for log in logs:
        text = log.read_text(errors="replace")
        if "FERRINUX-INIT: done, requesting orderly shutdown" not in text:
            problems.append(f"{log.name}: missing completion sentinel")
        meta_path = log.with_suffix(".meta")
        if not meta_path.exists():
            problems.append(f"{log.name}: missing metadata")
            continue
        meta = meta_path.read_text(errors="replace")
        match = re.search(r"\(([0-9a-f]{64})\)", meta)
        if not match or match.group(1) != expected_image:
            problems.append(f"{log.name}: image identity mismatch")
        qemu = re.search(r"qemu_exit=(\d+)", meta)
        if not qemu or qemu.group(1) not in {"0", "99"}:
            problems.append(f"{log.name}: abnormal QEMU exit metadata")

    attempt_dir = root / "logs" / "attempts"
    if attempt_dir.exists():
        for log in sorted(attempt_dir.glob("*.log")):
            text = log.read_text(errors="replace")
            other = [
                line for line in text.splitlines()
                if "FERRINUX-PANIC-MODEL" in line and "tsc era pit-fail" not in line
            ]
            if other:
                problems.append(f"{log.name}: unexpected panic model: {other}")

    print(f"comparisons={len(comparisons)} final_logs={len(logs)} reached_model={len(final)}")
    print("attempts:")
    for line in attempts:
        print(line)
    if retries:
        print("retries_or_nonfirst_finals=", len(retries))
    if problems:
        print("MATRIX-VALIDATE-FAIL")
        for problem in problems:
            print(problem)
        return 1
    print("MATRIX-VALIDATE-PASS")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(f"usage: {sys.argv[0]} MATRIX_ROOT EXPECTED_IMAGE_SHA256")
    raise SystemExit(main(Path(sys.argv[1]), sys.argv[2]))
