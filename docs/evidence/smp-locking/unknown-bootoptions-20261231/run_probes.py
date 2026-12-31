#!/usr/bin/env python3
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path('/home/jeremy/ferrinux')
OUT = Path('/tmp/opencode/unknown-probes')
QEMU = ROOT / '../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
REFERENCE = ROOT / '../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage'
CANDIDATE = ROOT / 'dist/ferrinux-mb1-x86_64.bin'
INITRAMFS = ROOT / '../ferrinux-ref/initramfs-test.cpio.gz'
BASE = 'console=ttyS0 panic=-1'
CASES = [
    ('baseline', BASE, 'normal'),
    ('bare-unknown', BASE + ' zz_unknown', 'normal'),
    ('env-unknown', BASE + ' zz_unknown=value', 'normal'),
    ('dotted-value-and-name', BASE + ' zz=value.with.dots zz.module=x', 'normal'),
    ('env-duplicate', BASE + ' foo=one foo=two', 'normal'),
    ('bootloader-filter', BASE + ' BOOT_IMAGE=/x kexec zz_unknown', 'normal'),
    ('after-dashes-only', BASE + ' -- after=value', 'normal'),
    ('unknown-before-dashes', BASE + ' unknown -- after=value', 'normal'),
    ('bare-init', BASE + ' init', 'normal'),
    ('bare-blacklist', BASE + ' initcall_blacklist', 'normal'),
    ('quiet-control', BASE + ' quiet', 'normal'),
    ('argv-overflow', BASE + ' ' + ' '.join(f'a{i}' for i in range(33)), 'panic'),
    ('env-overflow', BASE + ' ' + ' '.join(f'e{i}=v' for i in range(32)), 'panic'),
    ('after-dashes-overflow', BASE + ' -- ' + ' '.join(f'i{i}' for i in range(33)), 'panic'),
]

def interesting(path):
    result = []
    for raw in path.read_bytes().splitlines():
        if (b'Unknown kernel command line parameters' in raw
                or b'Kernel panic - not syncing: Too many boot' in raw
                or b'FERRINUX-PANIC-MODEL' in raw):
        # Remove only the timestamp prefix; message bytes remain exact.
            if b'] ' in raw:
                raw = raw.split(b'] ', 1)[1]
            result.append(raw.decode('utf-8', 'backslashreplace'))
    return result

def run_one(case, side, kernel, append):
    raw = OUT / case / 'raw'
    raw.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env['FERRINUX_QEMU'] = str(QEMU)
    env['FERRINUX_QEMU_LOGS'] = str(raw)
    cmd = [
        'bash', str(ROOT / 'tools/qemu/run_kernel.sh'),
        '--kernel', str(kernel), '--initramfs', str(INITRAMFS),
        '--tag', side, '--timeout', '60', '--append', append,
    ]
    proc = subprocess.run(cmd, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=90)
    logs = sorted(raw.glob(side + '-*.log'), key=lambda p: p.stat().st_mtime)
    if not logs:
        raise RuntimeError(f'no log for {case} {side}: {proc.stdout.decode()}')
    log = logs[-1]
    destination = OUT / case / (side + '.log')
    shutil.copyfile(log, destination)
    meta = Path(str(log) + '.meta')
    if meta.exists():
        shutil.copyfile(meta, OUT / case / (side + '.log.meta'))
    (OUT / case / (side + '.runner.log')).write_bytes(proc.stdout)
    return proc.returncode, destination

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    results = []
    for name, append, expectation in CASES:
        case = OUT / name
        case.mkdir(parents=True, exist_ok=True)
        (case / 'input.append').write_text(append + '\n')
        ref_rc, ref_log = run_one(name, 'reference', REFERENCE, append)
        cand_rc, cand_log = run_one(name, 'candidate', CANDIDATE, append)
        ref_lines = interesting(ref_log)
        cand_lines = interesting(cand_log)
        if expectation == 'normal':
            harness_ok = ref_rc == 0 and cand_rc == 0
        else:
            harness_ok = ref_rc != 0 and cand_rc != 0
        result = {
            'case': name, 'expectation': expectation, 'append': append,
            'reference_rc': ref_rc, 'candidate_rc': cand_rc,
            'reference': ref_lines, 'candidate': cand_lines,
            'lines_match': ref_lines == cand_lines,
            'message_match': ref_lines == cand_lines,
            'termination_match': ref_rc == cand_rc,
            'normal_harness_match': harness_ok,
        }
        result['message_pass'] = result['message_match'] and result['normal_harness_match']
        result['message_and_harness_pass'] = result['message_pass']
        result['probe_pass'] = result['message_and_harness_pass'] and result['termination_match']
        result['full_boot_pass'] = False if name == 'quiet-control' or expectation == 'panic' else None
        results.append(result)
        print(json.dumps(result), flush=True)
    (OUT / 'results.json').write_text(json.dumps(results, indent=2) + '\n')
    return 0 if all(r['probe_pass'] and r['full_boot_pass'] is not False for r in results) else 1

if __name__ == '__main__':
    sys.exit(main())
