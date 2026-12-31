from pathlib import Path
import re, sys

def window(path):
    lines = Path(path).read_text().splitlines()
    start = lines.index('RAR0:start')
    end = lines.index('RAR0:done', start)
    return [line for line in lines[start:end + 1] if not re.match(r'^\[\s*\d+\.\d+\]', line)]

ref = window(sys.argv[1])
rust = window(sys.argv[2])
if ref != rust:
    import difflib
    print('\n'.join(difflib.unified_diff(ref, rust, fromfile='reference', tofile='rust')))
    raise SystemExit(1)
print(f'RAR0 DIFF-PASS: {len(ref)} normalized lines')
