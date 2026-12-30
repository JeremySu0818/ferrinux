#!/usr/bin/env python3
"""Boot the current Rust payload without injection and record the normal control."""
from pathlib import Path
import hashlib
import json
import os
import subprocess

OUT = Path(os.environ.get('NORMAL_OUT', '/tmp/opencode/mpc-normal-rust'))
OUT.mkdir(parents=True, exist_ok=True)
LOG = OUT / 'rust.log'
for name in ('rust.log', 'probe.json'):
    (OUT / name).unlink(missing_ok=True)
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
ELF = '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = '/home/jeremy/ferrinux/docs/evidence/smp-locking/late-mpc-20261230/noioapic-all-enabled.cpio'
APPEND = 'console=ttyS0 panic=-1 nokaslr'
cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
    '-kernel', KERNEL, '-initrd', INITRD, '-append', APPEND,
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
    '-display', 'none', '-serial', f'file:{LOG}', '-no-reboot',
]
with (OUT / 'qemu-stderr.log').open('w') as stderr:
    proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=stderr)
    try:
        rc = proc.wait(timeout=60)
    except subprocess.TimeoutExpired:
        proc.terminate()
        try:
            rc = proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            rc = proc.wait()
text = LOG.read_text(errors='replace') if LOG.exists() else ''
result = {
    'qemu_exit': rc,
    'kernel_sha256': hashlib.sha256(Path(KERNEL).read_bytes()).hexdigest(),
    'elf_sha256': hashlib.sha256(Path(ELF).read_bytes()).hexdigest(),
    'initrd': INITRD,
    'append': APPEND,
    'smp': 4,
    'completion_seen': 'FERRINUX-INIT: done, requesting orderly shutdown' in text,
    'panic_seen': 'FERRINUX-PANIC-MODEL' in text or 'Kernel panic' in text,
    'log': str(LOG),
}
(OUT / 'probe.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result, indent=2))
