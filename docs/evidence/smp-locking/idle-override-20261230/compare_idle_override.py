#!/usr/bin/env python3
from pathlib import Path
import re
import sys

root = Path('/tmp/opencode/idle-override-qemu')
scenarios = [
    ('nomwait', 'idle-ref-nomwait', 'idle-rust-final-nomwait'),
    ('poll-order', 'idle-ref-poll-order', 'idle-rust-final-poll'),
    ('reverse', 'idle-ref-reverse', 'idle-rust-final-reverse'),
    ('invalid', 'idle-ref-invalid', 'idle-rust-final-invalid'),
    ('bare', 'idle-ref-bare', 'idle-rust-final-bare'),
    ('repeated', 'idle-ref-repeated', 'idle-rust-final-repeated'),
]
needles = (
    'Command line:',
    'Malformed early option',
    'process: using polling idle threads',
    'using polling idle threads',
    'ACPI: Shall use APIC/MADT table',
)
ts = re.compile(r'^\[\s*\d+\.\d+\] ')

def latest(tag):
    files = sorted(root.glob(tag + '-*.log'))
    if not files:
        raise RuntimeError(f'missing log for {tag}')
    return files[-1]

def observations(path):
    result = []
    for raw in path.read_text(errors='replace').splitlines():
        line = raw.rstrip('\r')
        if any(needle in line for needle in needles):
            result.append(ts.sub('', line, count=1))
    return result

errors = []
for name, ref_tag, rust_tag in scenarios:
    ref = latest(ref_tag)
    rust = latest(rust_tag)
    ref_obs = observations(ref)
    rust_obs = observations(rust)
    ok = ref_obs == rust_obs
    complete = 'FERRINUX-INIT: done, requesting orderly shutdown' in rust.read_text(errors='replace')
    panic = 'FERRINUX-PANIC-MODEL:' in rust.read_text(errors='replace')
    meta = Path(str(rust) + '.meta').read_text(errors='replace')
    image_ok = '5dc8322dec602633292b8709c4fa9539c5d957ecfccb18dda44d1399b901a9d8' in meta
    print(f'{name}: {"DIFF-PASS" if ok and complete and not panic and image_ok else "DIFF-FAIL"}')
    print(f'  reference={ref}')
    print(f'  rust={rust}')
    print(f'  reference observations={ref_obs!r}')
    print(f'  rust observations={rust_obs!r}')
    print(f'  completion={complete} model_panic={panic} image_ok={image_ok}')
    if not ok:
        errors.append(f'{name}: observations differ')
    if not complete:
        errors.append(f'{name}: incomplete Rust boot')
    if panic:
        errors.append(f'{name}: model panic')
    if not image_ok:
        errors.append(f'{name}: wrong image')
if errors:
    print('\n'.join(errors))
    sys.exit(1)
print('ALL IDLE DIFFERENTIALS PASS')
