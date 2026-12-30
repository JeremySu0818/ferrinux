#!/usr/bin/env python3
from pathlib import Path
import re
import sys

def observations(path):
    result = []
    for raw in Path(path).read_text(errors='replace').splitlines():
        line = re.sub(r'^\[[^]]+\] ', '', raw)
        if ('Your mptable is wrong' in line or line.startswith('type ')
                or '(____ptrval____)' in line
                or 'FERRINUX-PANIC-MODEL' in line
                or 'FERRINUX-INIT: done' in line):
            result.append(line)
    return result

if len(sys.argv) != 3:
    raise SystemExit('usage: compare_mpc_dump.py REFERENCE RUST')
a, b = observations(sys.argv[1]), observations(sys.argv[2])
print('REFERENCE')
print('\n'.join(a))
print('RUST')
print('\n'.join(b))
print('DUMP_SEQUENCE_MATCH', a == b)
print('REFERENCE_ROWS', sum('(____ptrval____)' in line for line in a))
print('RUST_ROWS', sum('(____ptrval____)' in line for line in b))
if a != b:
    import difflib
    print('\n'.join(difflib.unified_diff(a, b, fromfile='reference', tofile='rust', lineterm='')))
    raise SystemExit(1)
