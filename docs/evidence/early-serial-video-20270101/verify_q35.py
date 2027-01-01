#!/usr/bin/env python3
"""Verify a Q35 matrix archive's verdicts, attempts, and image identity."""
from pathlib import Path
import hashlib
import re
import sys
import tarfile


def main():
    archive = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(
        Path(__file__).with_name("q35-logs.tar.gz"))
    expected_image = sys.argv[2] if len(sys.argv) > 2 else None
    with tarfile.open(archive, "r:gz") as tar:
        names = tar.getnames()
        comparisons = [name for name in names if name.startswith("cmp-") and name.endswith(".txt")]
        assert len(comparisons) == 20, len(comparisons)
        diff_pass = sum(tar.extractfile(name).read().count(b"DIFF-PASS") for name in comparisons)
        diff_fail = sum(tar.extractfile(name).read().count(b"DIFF-FAIL") for name in comparisons)
        assert diff_pass == 20 and diff_fail == 0, (diff_pass, diff_fail)
        attempts = tar.extractfile("attempts.txt").read().decode().splitlines()
        assert len(attempts) == 8, attempts
        assert all("final=reached-model" in line for line in attempts), attempts
        if expected_image:
            for name in names:
                if not name.endswith(".meta"):
                    continue
                text = tar.extractfile(name).read().decode(errors="replace")
                match = re.search(r"\(([0-9a-f]{64})\)", text)
                assert match and match.group(1) == expected_image, (name, text)
        retries = [line for line in attempts if "attempts=1 " not in line]
        print(f"verified {len(comparisons)} comparisons and {len(attempts)} boots; "
              f"{len(retries)} boot(s) required retries")
        for line in attempts:
            print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
