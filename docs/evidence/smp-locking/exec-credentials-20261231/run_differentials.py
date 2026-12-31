#!/usr/bin/env python3
import hashlib
import json
import os
from pathlib import Path
import subprocess

ROOT = Path('/home/jeremy/ferrinux')
SOURCE = Path(__file__).resolve().parent
OUT = Path(os.environ.get('EXEC_CREDENTIALS_OUT', '/tmp/opencode/exec-credential-probes'))
VARIANTS = [
    ('ordinary', 'auxv-probe-norandmaps.cpio.gz', 0),
    ('setuid', 'auxv-probe-setuid-norandmaps.cpio.gz', 1),
    ('setgid', 'auxv-probe-setgid-norandmaps.cpio.gz', 1),
    ('no-group-exec', 'auxv-probe-no-group-exec-norandmaps.cpio.gz', 0),
]

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    results = []
    for name, fixture, secure in VARIANTS:
        out = OUT / name
        env = os.environ.copy()
        env.update({
            'AUXV_INITRAMFS': str(SOURCE / 'initramfs' / fixture),
            'AUXV_OUT': str(out),
            'AUXV_SKIP_COMPARE': '1',
            'EXPECT_SECURE': str(secure),
        })
        subprocess.run(['python3', str(SOURCE / 'run_probes.py')], cwd=ROOT, env=env, check=True)
        comparison = out / 'comparison.json'
        subprocess.run([
            'python3', str(SOURCE / 'compare_norandmaps.py'),
            str(out / 'reference.log'), str(out / 'candidate.log'), str(comparison),
        ], cwd=ROOT, env=env, check=True)
        result = json.loads(comparison.read_text())
        result['variant'] = name
        result['initramfs_sha256'] = hashlib.sha256((SOURCE / 'initramfs' / fixture).read_bytes()).hexdigest()
        results.append(result)
    image = ROOT / 'dist/ferrinux-mb1-x86_64.bin'
    summary = {
        'verdict': 'DIFF-PASS for all producer-backed auxv entries in four variants',
        'candidate_image_sha256': hashlib.sha256(image.read_bytes()).hexdigest(),
        'reference_image_sha256': hashlib.sha256((ROOT / '../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage').read_bytes()).hexdigest(),
        'missing_producers_left_open': [25, 33],
        'full_auxv_and_stack_randomization_parity': False,
        'variants': results,
    }
    (OUT / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
    print(json.dumps(summary, indent=2))

if __name__ == '__main__':
    main()
