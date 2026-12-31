#!/usr/bin/env python3
import json
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path('/home/jeremy/ferrinux')
OUT = Path('/tmp/opencode/overflow-termination-probes-final')
QEMU = ROOT / '../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
REFERENCE = ROOT / '../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage'
CANDIDATE = ROOT / 'dist/ferrinux-mb1-x86_64.bin'
INITRAMFS = ROOT / '../ferrinux-ref/initramfs-test.cpio.gz'
BASE = 'console=ttyS0 panic=-1'
ARGV = ' '.join(f'a{i}' for i in range(33))
ENV = ' '.join(f'e{i}=v' for i in range(32))
AFTER = ' '.join(f'i{i}' for i in range(33))
CASES = [
    ('baseline', BASE, 'normal', 20),
    ('bare-unknown', BASE + ' zz_unknown', 'normal', 20),
    ('after-dashes-only', BASE + ' -- after=value', 'normal', 20),
    ('argv-overflow', BASE + ' ' + ARGV, 'panic', 20),
    ('env-overflow', BASE + ' ' + ENV, 'panic', 20),
    ('after-dashes-overflow', BASE + ' -- ' + AFTER, 'panic', 20),
    ('panic-zero', 'console=ttyS0 panic=0 ' + ARGV, 'timeout', 8),
    ('panic-one', 'console=ttyS0 panic=1 ' + ARGV, 'panic', 20),
    ('panic-invalid', 'console=ttyS0 panic=abc ' + ARGV, 'timeout', 8),
    ('panic-bare', 'console=ttyS0 panic ' + ARGV, 'timeout', 8),
]

def interesting(path):
    result = []
    needles = (b'Unknown kernel command line parameters', b'Kernel panic - not syncing: Too many boot',
               b'Rebooting in', b'invalid for parameter', b'---[ end Kernel panic')
    for raw in path.read_bytes().splitlines():
        if any(needle in raw for needle in needles):
            if b'] ' in raw:
                raw = raw.split(b'] ', 1)[1]
            result.append(raw.decode('utf-8', 'backslashreplace'))
    return result

def run_one(case, side, kernel, append, timeout):
    raw = OUT / case / 'raw'
    raw.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env['FERRINUX_QEMU'] = str(QEMU)
    env['FERRINUX_QEMU_LOGS'] = str(raw)
    cmd = ['bash', str(ROOT / 'tools/qemu/run_kernel.sh'), '--kernel', str(kernel),
           '--initramfs', str(INITRAMFS), '--tag', side, '--timeout', str(timeout),
           '--append', append]
    proc = subprocess.run(cmd, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=timeout + 20)
    logs = sorted(raw.glob(side + '-*.log'), key=lambda p: p.stat().st_mtime)
    if not logs:
        raise RuntimeError(f'no log for {case} {side}: {proc.stdout.decode()}')
    log = logs[-1]
    shutil.copyfile(log, OUT / case / (side + '.log'))
    meta = Path(str(log) + '.meta')
    if meta.exists():
        shutil.copyfile(meta, OUT / case / (side + '.log.meta'))
    (OUT / case / (side + '.runner.log')).write_bytes(proc.stdout)
    return proc.returncode, log

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    results = []
    for name, append, expectation, timeout in CASES:
        case = OUT / name
        case.mkdir(parents=True, exist_ok=True)
        (case / 'input.append').write_text(append + '\n')
        ref_rc, ref_log = run_one(name, 'reference', REFERENCE, append, timeout)
        cand_rc, cand_log = run_one(name, 'candidate', CANDIDATE, append, timeout)
        ref_lines = interesting(ref_log)
        cand_lines = interesting(cand_log)
        ref_meta = Path(str(ref_log) + '.meta').read_text()
        cand_meta = Path(str(cand_log) + '.meta').read_text()
        ref_qemu = next(line for line in ref_meta.splitlines() if line.startswith('# qemu_exit='))
        cand_qemu = next(line for line in cand_meta.splitlines() if line.startswith('# qemu_exit='))
        result = {
            'case': name, 'expectation': expectation, 'append': append,
            'reference_rc': ref_rc, 'candidate_rc': cand_rc,
            'reference_qemu': ref_qemu, 'candidate_qemu': cand_qemu,
            'reference': ref_lines, 'candidate': cand_lines,
            'lines_match': ref_lines == cand_lines,
            'termination_match': ref_rc == cand_rc and ref_qemu == cand_qemu,
        }
        if expectation == 'normal':
            result['probe_pass'] = ref_rc == 0 and cand_rc == 0 and result['lines_match']
        elif expectation == 'panic':
            result['probe_pass'] = ref_rc == 4 and cand_rc == 4 and result['lines_match'] and result['termination_match']
        else:
            result['probe_pass'] = ref_rc == 3 and cand_rc == 3 and result['lines_match'] and result['termination_match']
        results.append(result)
        print(json.dumps(result), flush=True)
    (OUT / 'results.json').write_text(json.dumps(results, indent=2) + '\n')
    return 0 if all(r['probe_pass'] for r in results) else 1

if __name__ == '__main__':
    raise SystemExit(main())
