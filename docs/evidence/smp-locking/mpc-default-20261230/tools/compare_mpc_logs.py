#!/usr/bin/env python3
"""Compare the behavior-bearing MPC/topology lines from two boot logs."""
from pathlib import Path
import difflib
import re
import sys

NEEDLES = (
    'Intel MultiProcessor', 'Default MP configuration', 'Processor #',
    'Unknown bustype', 'Unknown standard configuration', '???',
    'IOAPIC[', 'BIOS bug, no explicit IRQ entries', 'ELCR',
    'ExtINT', '..TIMER:', 'CPU topo:', 'Allowing ', 'FERRINUX-INIT: done',
    'FERRINUX-PANIC-MODEL', 'Kernel panic',
)

def lines(path):
    result = []
    for raw in Path(path).read_text(errors='replace').splitlines():
        text = re.sub(r'^\[[^]]+\]\s*', '', raw)
        if any(needle in text for needle in NEEDLES):
            result.append(text)
    return result

if len(sys.argv) != 3:
    raise SystemExit('usage: compare_mpc_logs.py REFERENCE_LOG RUST_LOG')
a, b = lines(sys.argv[1]), lines(sys.argv[2])
print('REFERENCE_LINES', len(a), 'RUST_LINES', len(b))
print('SEQUENCE_MATCH', a == b)
if a != b:
    print('\n'.join(difflib.unified_diff(a, b, fromfile='reference', tofile='rust', lineterm='')))
