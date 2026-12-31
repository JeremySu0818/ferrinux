#!/usr/bin/env python3
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path('/home/jeremy/ferrinux')
OUT = Path(os.environ.get('AUXV_OUT', '/tmp/opencode/secure-exec-auxv-probes'))
QEMU = ROOT / '../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
REFERENCE = ROOT / '../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage'
CANDIDATE = ROOT / 'dist/ferrinux-mb1-x86_64.bin'
INITRAMFS = Path(os.environ.get('AUXV_INITRAMFS', '/tmp/opencode/auxv-probe-norandmaps.cpio.gz'))
APPEND = 'console=ttyS0 panic=-1 norandmaps'

def run_one(side, kernel):
    raw = OUT / 'raw'
    raw.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env['FERRINUX_QEMU'] = str(QEMU)
    env['FERRINUX_QEMU_LOGS'] = str(raw)
    cmd = ['bash', str(ROOT / 'tools/qemu/run_kernel.sh'), '--kernel', str(kernel),
           '--initramfs', str(INITRAMFS), '--tag', side, '--timeout', '60',
           '--append', APPEND, '--marker', 'AUXPTR ']
    proc = subprocess.run(cmd, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=90)
    logs = sorted(raw.glob(side + '-*.log'), key=lambda p: p.stat().st_mtime)
    if not logs:
        raise RuntimeError(f'no log for {side}: {proc.stdout.decode()}')
    log = logs[-1]
    shutil.copyfile(log, OUT / f'{side}.log')
    meta = Path(str(log) + '.meta')
    if meta.exists():
        shutil.copyfile(meta, OUT / f'{side}.log.meta')
    (OUT / f'{side}.runner.log').write_bytes(proc.stdout)
    print(side, 'runner_exit', proc.returncode, 'log', log, flush=True)
    return proc.returncode, log

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    ref_rc, ref_log = run_one('reference', REFERENCE)
    cand_rc, cand_log = run_one('candidate', CANDIDATE)
    if ref_rc != 0 or cand_rc != 0:
        raise SystemExit(1)
    if os.environ.get('AUXV_SKIP_COMPARE') != '1':
        subprocess.run(['python3', '/tmp/opencode/compare_secure_auxv.py',
                        str(ref_log), str(cand_log), str(OUT / 'comparison.json')], check=True)

if __name__ == '__main__':
    main()
