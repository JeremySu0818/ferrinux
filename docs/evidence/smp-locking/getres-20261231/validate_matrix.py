#!/usr/bin/env python3
"""Validate the matrix, allowing only explicit PIT-calibration retries."""
import re
import sys
from pathlib import Path

PIT = "FERRINUX-PANIC-MODEL: tsc era pit-fail"


def main(root: Path, expected_image: str) -> int:
    problems = []
    comparisons = sorted(root.glob("cmp-*.txt"))
    if len(comparisons) != 20:
        problems.append(f"expected 20 comparisons, found {len(comparisons)}")
    for path in comparisons:
        text = path.read_text(errors="replace")
        if not re.search(r"^VERDICT:? DIFF-PASS(?:\s|$)", text, re.M):
            problems.append(f"{path.name}: missing DIFF-PASS")
        if path.name.startswith("cmp-reg-") and "QEMU emulator version 11.1.4" not in text:
            problems.append(f"{path.name}: wrong QEMU identity")

    attempts_path = root / "attempts.txt"
    attempts = attempts_path.read_text(errors="replace").splitlines() if attempts_path.exists() else []
    if len(attempts) != 8:
        problems.append(f"expected 8 boot attempts, found {len(attempts)}")
    names = []
    for line in attempts:
        match = re.fullmatch(r"(\w+) attempts=(\d+) final=reached-model", line)
        if not match:
            problems.append(f"invalid attempt record: {line}")
            continue
        name, count = match.group(1), int(match.group(2))
        names.append(name)
        if not 1 <= count <= 5:
            problems.append(f"{name}: invalid retry count {count}")
            continue
        for attempt in range(1, count):
            log = root / "logs" / "attempts" / f"{name}.try{attempt}.log"
            if not log.exists():
                problems.append(f"{name}: missing failed attempt {attempt} log")
                continue
            text = log.read_text(errors="replace")
            if PIT not in text:
                problems.append(f"{name}: attempt {attempt} is not a PIT failure")
            other = [
                line for line in text.splitlines()
                if "FERRINUX-PANIC-MODEL" in line and PIT not in line
            ]
            if other:
                problems.append(f"{name}: unexpected panic in attempt {attempt}: {other}")

    logs = sorted((root / "logs").glob("*.log"))
    if len(logs) != 8:
        problems.append(f"expected 8 final logs, found {len(logs)}")
    for log in logs:
        text = log.read_text(errors="replace")
        if "FERRINUX-INIT: done, requesting orderly shutdown" not in text:
            problems.append(f"{log.name}: missing completion sentinel")
        if "FERRINUX-PANIC-MODEL" in text:
            problems.append(f"{log.name}: unexpected model panic")
        meta_path = log.with_suffix(".meta")
        if not meta_path.exists():
            problems.append(f"{log.name}: missing metadata")
            continue
        meta = meta_path.read_text(errors="replace")
        if "QEMU emulator version 11.1.4" not in meta:
            problems.append(f"{log.name}: wrong QEMU metadata")
        match = re.search(r"\(([0-9a-f]{64})\)", meta)
        if not match or match.group(1) != expected_image:
            problems.append(f"{log.name}: image identity mismatch")
        qemu = re.search(r"qemu_exit=(\d+)", meta)
        if not qemu or qemu.group(1) not in {"0", "99"}:
            problems.append(f"{log.name}: abnormal QEMU exit metadata")

    print(f"comparisons={len(comparisons)} final_logs={len(logs)} reached_model={len(attempts)}")
    print("attempts:")
    for line in attempts:
        print(line)
    if problems:
        print("MATRIX-VALIDATE-FAIL")
        for problem in problems:
            print(problem)
        return 1
    print("MATRIX-VALIDATE-PASS")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: validate_matrix.py MATRIX_ROOT EXPECTED_IMAGE_SHA256")
    raise SystemExit(main(Path(sys.argv[1]), sys.argv[2]))
