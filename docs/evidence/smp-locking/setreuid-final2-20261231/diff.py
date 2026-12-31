from pathlib import Path
import re, sys

def window(path):
    lines = Path(path).read_text().splitlines()
    start = lines.index('SETREUID:start')
    end = lines.index('SETREUID:done', start)
    return [re.sub(r'^\[\s*\d+\.\d+\]\s*', '', line) for line in lines[start:end + 1]]

ref = window(sys.argv[1])
rust = window(sys.argv[2])
if ref != rust:
    import difflib
    print('\n'.join(difflib.unified_diff(ref, rust, fromfile='reference', tofile='rust')))
    raise SystemExit(1)
print(f'SETREUID DIFF-PASS: {len(ref)} normalized lines')
