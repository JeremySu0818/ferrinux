#!/usr/bin/env python3
import hashlib
import json
import os
import re
from pathlib import Path

ROOT = Path('/home/jeremy/ferrinux')
OUT = Path(os.environ.get('IOPERM_PROBE_OUT', '/tmp/opencode/ioperm-probes2'))
EXPECTED = {
    'ordinary': [
        'IOPERM_ZERO=ffffffffffffffea',
        'IOPERM_RAISE=0000000000000000',
        'IOPERM_SAME=0000000000000000',
        'IOPERM_LOWER=0000000000000000',
        'IOPERM_INVALID=ffffffffffffffea',
        'IOPERM_LAST=0000000000000000',
        'IOPERM_PORT=0000000000000000',
        'IOPL_RESTORE=0000000000000000',
        'IOPL_RFLAGS=0000000000000000',
    ],
    'setuid': [
        'IOPERM_ZERO=ffffffffffffffea',
        'IOPERM_RAISE=ffffffffffffffff',
        'IOPERM_SAME=ffffffffffffffff',
        'IOPERM_LOWER=0000000000000000',
        'IOPERM_INVALID=ffffffffffffffea',
        'IOPERM_LAST=ffffffffffffffff',
        'IOPERM_PORT=ffffffffffffffff',
        'IOPL_RESTORE=0000000000000000',
        'IOPL_RFLAGS=0000000000000000',
    ],
}

def lines(path):
    return [line for line in path.read_text(errors='replace').splitlines()
            if line.startswith('IOPERM_') or line.startswith('IOPL_')]

def main():
    candidate_image = hashlib.sha256((ROOT / 'dist/ferrinux-mb1-x86_64.bin').read_bytes()).hexdigest()
    reference_image = hashlib.sha256((ROOT / '../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage').read_bytes()).hexdigest()
    variants = []
    for variant in ['ordinary', 'setuid']:
        ref = OUT / variant / 'reference.log'
        cand = OUT / variant / 'candidate.log'
        ref_lines = lines(ref)
        cand_lines = lines(cand)
        assert ref_lines == EXPECTED[variant], (variant, ref_lines)
        assert cand_lines == EXPECTED[variant], (variant, cand_lines)
        for side, path, expected_image in [('reference', ref, reference_image), ('candidate', cand, candidate_image)]:
            meta = Path(str(path) + '.meta').read_text()
            match = re.search(r'^# kernel: .*\(([0-9a-f]{64})\)', meta, re.M)
            assert match and match.group(1) == expected_image, (variant, side, meta)
        variants.append({
            'variant': variant,
            'verdict': 'DIFF-PASS for ioperm return sequence, bitmap I/O, and RFLAGS',
            'return_sequence': cand_lines,
            'reference_qemu_exit': re.search(r'^# qemu_exit=(\d+)', Path(str(ref) + '.meta').read_text(), re.M).group(1),
            'candidate_qemu_exit': re.search(r'^# qemu_exit=(\d+)', Path(str(cand) + '.meta').read_text(), re.M).group(1),
            'initramfs_sha256': hashlib.sha256(Path(f'/tmp/opencode/ioperm-probe-{variant}.cpio.gz').read_bytes()).hexdigest(),
        })
    result = {
        'verdict': 'DIFF-PASS for bounded unshared ioperm and TSS bitmap observations',
        'candidate_image_sha256': candidate_image,
        'reference_image_sha256': reference_image,
        'full_boot_sharing_lockdown_and_GP_parity': False,
        'variants': variants,
    }
    (OUT / 'comparison.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))

if __name__ == '__main__':
    main()
