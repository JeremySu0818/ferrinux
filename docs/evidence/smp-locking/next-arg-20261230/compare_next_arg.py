#!/usr/bin/env python3
from pathlib import Path
import re
import sys

image = '99f25c63f6591451ef93d0db77d8c65d78c1cd0726f288c0ecbac7ccd880fc51'
scenarios = [
    ('quoted-hyphen', Path('/tmp/opencode/next-arg-qemu'), 'next-arg-ref-quoted', 'next-arg-rust-final-quoted'),
    ('delimiter', Path('/tmp/opencode/next-arg-qemu'), 'next-arg-ref-delimiter', 'next-arg-rust-final-delimiter'),
    ('nomwait', Path('/tmp/opencode/idle-override-qemu'), 'idle-ref-nomwait', 'idle-rust-final2-nomwait'),
    ('poll-order', Path('/tmp/opencode/idle-override-qemu'), 'idle-ref-poll-order', 'idle-rust-final2-poll'),
    ('reverse', Path('/tmp/opencode/idle-override-qemu'), 'idle-ref-reverse', 'idle-rust-final2-reverse'),
    ('invalid', Path('/tmp/opencode/idle-override-qemu'), 'idle-ref-invalid', 'idle-rust-final2-invalid'),
    ('bare', Path('/tmp/opencode/idle-override-qemu'), 'idle-ref-bare', 'idle-rust-final2-bare'),
    ('repeated', Path('/tmp/opencode/idle-override-qemu'), 'idle-ref-repeated', 'idle-rust-final2-repeated'),
]
needles = ('Command line:', 'Malformed early option', 'process: using polling idle threads',
           'using polling idle threads', 'ACPI: Shall use APIC/MADT table')
ts = re.compile(r'^\[\s*\d+\.\d+\] ')

def latest(root, tag):
    files = sorted(root.glob(tag + '-*.log'))
    if not files:
        raise RuntimeError(f'missing {tag}')
    return files[-1]

def observations(path):
    result = []
    for raw in path.read_text(errors='replace').splitlines():
        line = raw.rstrip('\r')
        if any(needle in line for needle in needles):
            result.append(ts.sub('', line, count=1))
    return result

errors = []
for name, root, ref_tag, rust_tag in scenarios:
    ref = latest(root, ref_tag)
    rust = latest(root, rust_tag)
    ref_obs = observations(ref)
    rust_obs = observations(rust)
    text = rust.read_text(errors='replace')
    complete = 'FERRINUX-INIT: done, requesting orderly shutdown' in text
    panic = 'FERRINUX-PANIC-MODEL:' in text
    image_ok = image in Path(str(rust) + '.meta').read_text(errors='replace')
    ok = ref_obs == rust_obs and complete and not panic and image_ok
    print(f'{name}: {"DIFF-PASS" if ok else "DIFF-FAIL"}')
    print(f'  reference={ref}')
    print(f'  rust={rust}')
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
print('ALL NEXT_ARG DIFFERENTIALS PASS')
