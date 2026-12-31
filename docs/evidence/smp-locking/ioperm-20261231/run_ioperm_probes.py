#!/usr/bin/env python3
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path('/home/jeremy/ferrinux')
OUT = Path(os.environ.get('IOPERM_PROBE_OUT', '/tmp/opencode/ioperm-probes-final'))
QEMU = ROOT / '../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
REFERENCE = ROOT / '../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage'
CANDIDATE = ROOT / 'dist/ferrinux-mb1-x86_64.bin'
MAX_ATTEMPTS = 5

def run_one(variant, side, kernel):
    fixture = Path(f'/tmp/opencode/ioperm-probe-{variant}.cpio.gz')
    raw = OUT / variant / 'raw'
    attempts = raw / 'attempts'
    attempts.mkdir(parents=True, exist_ok=True)
    for attempt in range(1, MAX_ATTEMPTS + 1):
        env = os.environ.copy()
        env['FERRINUX_QEMU'] = str(QEMU)
        env['FERRINUX_QEMU_LOGS'] = str(raw)
        timeout = '60' if variant == 'ordinary' else '30'
        cmd = ['bash', str(ROOT / 'tools/qemu/run_kernel.sh'), '--kernel', str(kernel),
               '--initramfs', str(fixture), '--tag', f'{variant}-{side}-try{attempt}',
               '--timeout', timeout, '--append', 'console=ttyS0 panic=-1 norandmaps',
               '--marker', 'IOPL_RFLAGS=']
        proc = subprocess.run(cmd, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, timeout=100)
        logs = sorted(raw.glob(f'{variant}-{side}-try{attempt}-*.log'), key=lambda p: p.stat().st_mtime)
        if not logs:
            (attempts / f'{variant}-{side}.try{attempt}.runner').write_bytes(proc.stdout)
            continue
        log = logs[-1]
        shutil.copyfile(log, attempts / f'{variant}-{side}.try{attempt}.log')
        meta = Path(str(log) + '.meta')
        if meta.exists():
            shutil.copyfile(meta, attempts / f'{variant}-{side}.try{attempt}.log.meta')
        (attempts / f'{variant}-{side}.try{attempt}.runner').write_bytes(proc.stdout)
        text = log.read_text(errors='replace')
        if 'IOPL_RFLAGS=' in text:
            shutil.copyfile(log, OUT / variant / f'{side}.log')
            if meta.exists():
                shutil.copyfile(meta, OUT / variant / f'{side}.log.meta')
            (OUT / variant / f'{side}.runner.log').write_bytes(proc.stdout)
            print(variant, side, 'attempt', attempt, 'runner_exit', proc.returncode, 'log', log, flush=True)
            return
        print(variant, side, 'attempt', attempt, 'missing IOPL_RFLAGS; retrying', flush=True)
    raise RuntimeError(f'{variant}/{side} did not reach IOPL_RFLAGS after {MAX_ATTEMPTS} attempts')

def main():
    for variant in ['ordinary', 'setuid']:
        for side, kernel in [('reference', REFERENCE), ('candidate', CANDIDATE)]:
            run_one(variant, side, kernel)

if __name__ == '__main__':
    main()
