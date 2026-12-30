#!/usr/bin/env python3
from pathlib import Path
import re
import sys

image = 'dab1dd5b5373b7252c6125475448004a1ba7084439f5992e095d13677bbb7d49'
next_root = Path('/tmp/opencode/next-arg-qemu')
idle_root = Path('/tmp/opencode/idle-override-qemu')
rust_root = Path('/tmp/opencode/final-controls-qemu')
scenarios = [
    ('quoted-hyphen', next_root, 'next-arg-ref-quoted', 'early-next-quoted'),
    ('delimiter', next_root, 'next-arg-ref-delimiter', 'early-next-delimiter'),
    ('nomwait', idle_root, 'idle-ref-nomwait', 'early-next-nomwait'),
    ('poll-order', idle_root, 'idle-ref-poll-order', 'early-next-poll'),
    ('reverse', idle_root, 'idle-ref-reverse', 'early-next-reverse'),
    ('invalid', idle_root, 'idle-ref-invalid', 'early-next-invalid'),
    ('bare', idle_root, 'idle-ref-bare', 'early-next-bare'),
    ('repeated', idle_root, 'idle-ref-repeated', 'early-next-repeated'),
]
needles = ('Command line:', 'Malformed early option', 'process: using polling idle threads',
           'using polling idle threads', 'ACPI: Shall use APIC/MADT table')
ts = re.compile(r'^\[\s*\d+\.\d+\] ')

def latest(root, tag):
    files = sorted(root.glob(tag + '-*.log'))
    if not files:
        raise RuntimeError(f'missing {tag} in {root}')
    return files[-1]

def observations(path):
    result = []
    for raw in path.read_text(errors='replace').splitlines():
        line = raw.rstrip('\r')
        if any(needle in line for needle in needles):
            result.append(ts.sub('', line, count=1))
    return result

errors = []
for name, ref_root, ref_tag, rust_tag in scenarios:
    ref = latest(ref_root, ref_tag)
    rust = latest(rust_root, rust_tag)
    ref_obs = observations(ref)
    rust_obs = observations(rust)
    text = rust.read_text(errors='replace')
    complete = 'FERRINUX-INIT: done, requesting orderly shutdown' in text
    panic = 'FERRINUX-PANIC-MODEL:' in text
    image_ok = image in Path(str(rust) + '.meta').read_text(errors='replace')
    ok = ref_obs == rust_obs and complete and not panic and image_ok
    print(f'{name}: {"DIFF-PASS" if ok else "DIFF-FAIL"}')
    print(f'  reference observations={ref_obs!r}')
    print(f'  rust observations={rust_obs!r}')
    print(f'  completion={complete} model_panic={panic} image_ok={image_ok}')
    if ref_obs != rust_obs:
        errors.append(f'{name}: observations differ')
    if not complete or panic or not image_ok:
        errors.append(f'{name}: boot/image check failed')
if errors:
    print('\n'.join(errors))
    sys.exit(1)
print('ALL FINAL EARLY-OPTION CONTROLS PASS')
