#!/usr/bin/env python3
import difflib
import re
import sys
from pathlib import Path


def normalized(path):
    result = []
    for line in Path(path).read_text().splitlines():
        line = line.replace("\r", "")
        line = re.sub(r"\[\s*\d+\.\d{6}\] ", "", line)
        result.append(line)
    return result


reference, candidate = map(normalized, sys.argv[1:3])
matcher = difflib.SequenceMatcher(None, reference, candidate, autojunk=False)
for tag, i1, i2, j1, j2 in matcher.get_opcodes():
    if tag == "equal":
        continue
    print(f"{tag} reference {i1 + 1}..{i2} candidate {j1 + 1}..{j2}")
    for line in reference[i1:i2]:
        print("REF", line)
    for line in candidate[j1:j2]:
        print("CAND", line)
