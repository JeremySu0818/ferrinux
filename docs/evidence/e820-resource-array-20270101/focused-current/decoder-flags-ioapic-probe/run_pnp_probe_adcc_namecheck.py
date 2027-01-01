from pathlib import Path
import hashlib
import json
import os
import subprocess
import time

ROOT = Path('/home/jeremy/ferrinux')
OUT = Path('/tmp/opencode/root-window-pnp-probe-adcc-namecheck')
KERNEL = Path('/tmp/opencode/root-window-decoder-image-adcc08d5.bin')
ELF = ROOT / 'rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = Path('/home/jeremy/ferrinux-ref/initramfs-test.cpio.gz')
QEMU = Path('/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64')
EXPECTED = 'adcc08d5e7693ffeac43d2684879e0a7d493a3106e5129cbd6d649088965b56d'
GDB_SOCK = '/tmp/opencode/root-window-pnp-adcc-namecheck-gdb.sock'
MONITOR = OUT / 'monitor.sock'
LOG = OUT / 'candidate.log'

def sha256(path):
    h = hashlib.sha256()
    with path.open('rb') as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()

if OUT.exists():
    raise SystemExit(f'refusing to overwrite {OUT}')
OUT.mkdir(parents=True)
if sha256(KERNEL) != EXPECTED:
    raise SystemExit('image hash mismatch')
for path in (GDB_SOCK, str(MONITOR)):
    try:
        os.unlink(path)
    except FileNotFoundError:
        pass
cmd = [
    str(QEMU), '-machine', 'q35', '-cpu', 'qemu64', '-m', '4096', '-smp', '4',
    '-kernel', str(KERNEL), '-initrd', str(INITRD),
    '-append', 'console=ttyS0 panic=-1',
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
    '-display', 'none', '-serial', f'file:{LOG}', '-no-reboot', '-S',
    '-monitor', f'unix:{MONITOR},server=on,wait=off',
    '-gdb', f'unix:{GDB_SOCK},server=on,wait=off',
]
with (OUT / 'qemu-stderr.log').open('w') as err:
    proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=err)
expected_stop = False
try:
    deadline = time.monotonic() + 10
    while not Path(GDB_SOCK).exists() and time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f'QEMU exited early: {proc.poll()}')
        time.sleep(0.05)
    if not Path(GDB_SOCK).exists():
        raise RuntimeError('GDB socket did not appear')
    result = subprocess.run(
        ['gdb', '-q', '-batch', '-ex', 'source /tmp/opencode/root_window_pnp_probe_adcc_namecheck.gdb'],
        text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=90,
    )
    (OUT / 'gdb.log').write_text(result.stdout)
    print(result.stdout)
    expected_stop = 'PANIC_PNP' in result.stdout
    if result.returncode != 0 and not expected_stop:
        raise RuntimeError(f'GDB failed: {result.returncode}')
finally:
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    receipt = {
        'qemu_exit': proc.returncode,
        'kernel_sha256': sha256(KERNEL),
        'elf_sha256': sha256(ELF),
        'initrd_sha256': sha256(INITRD),
        'gdb_log': str(OUT / 'gdb.log'),
        'serial_log': str(LOG),
        'diagnostic_expected_stop': expected_stop,
    }
    (OUT / 'probe.json').write_text(json.dumps(receipt, indent=2) + '\n')
    print(json.dumps(receipt, indent=2))
if not expected_stop:
    raise SystemExit('probe did not reach the expected PNP panic breakpoint')
