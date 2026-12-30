from pathlib import Path
import hashlib
import json
import os
import socket
import subprocess
import time

OUT = Path(os.environ.get('NO_MPS_OUT', '/tmp/opencode/no-mps-no-madt-rust'))
os.environ['NO_MPS_OUT'] = str(OUT)
OUT.mkdir(parents=True, exist_ok=True)
for name in ('rust.log', 'rust.log.meta', 'monitor.sock', 'gdb.sock', 'injection.json', 'probe.json', 'qemu-stderr.log'):
    (OUT / name).unlink(missing_ok=True)
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
ELF = '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = '/tmp/opencode/initrd-scan-duplicate.cpio'
APPEND = 'console=ttyS0 panic=-1 nokaslr acpi_apic_instance=3'
INITRD = os.environ.get('NO_MPS_INITRD', INITRD)
APPEND = os.environ.get('NO_MPS_APPEND', APPEND)
nm = subprocess.check_output(['nm', '-n', ELF], text=True)
breakpoint = None
for line in nm.splitlines():
    fields = line.split()
    if len(fields) >= 3 and 'f16e_smp_scan_config' in fields[2]:
        breakpoint = int(fields[0], 16)
        break
if breakpoint is None:
    raise RuntimeError('Rust MPS scan symbol not found')
LOG = OUT / 'rust.log'
MONITOR = OUT / 'monitor.sock'
GDB = OUT / 'gdb.sock'
cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
    '-kernel', KERNEL, '-initrd', INITRD, '-append', APPEND,
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
    '-display', 'none', '-serial', f'file:{LOG}', '-no-reboot', '-S',
    '-monitor', f'unix:{MONITOR},server=on,wait=off',
    '-gdb', f'unix:{GDB},server=on,wait=off',
]
stderr = (OUT / 'qemu-stderr.log').open('w')
proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=stderr)

def drain(sock):
    chunks = []
    while True:
        try:
            data = sock.recv(65536)
            if not data:
                break
            chunks.append(data)
        except socket.timeout:
            break
    return b''.join(chunks)

error = None
try:
    deadline = time.monotonic() + 5
    while (not MONITOR.exists() or not GDB.exists()) and time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f'QEMU exited early: {proc.poll()}')
        time.sleep(0.01)
    if not MONITOR.exists() or not GDB.exists():
        raise RuntimeError('QEMU sockets did not appear')
    gdb_result = subprocess.run([
        'gdb', '-q', '-batch', '-ex', f'file {ELF}', '-ex', f'target remote {GDB}',
        '-ex', f'hbreak *{breakpoint:#x}', '-ex', 'continue',
        '-ex', 'maintenance packet Qqemu.PhyMemMode:1',
        '-ex', 'source /tmp/opencode/no_mps_no_madt_inject.py',
        '-ex', 'delete', '-ex', 'detach',
    ], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=45)
    (OUT / 'gdb.log').write_text(gdb_result.stdout)
    print(gdb_result.stdout)
    if gdb_result.returncode != 0 or 'NO_MPS_INJECTION_VERIFIED' not in gdb_result.stdout:
        raise RuntimeError('GDB injection did not complete')
    injection = json.loads((OUT / 'injection.json').read_text())
    if not injection.get('injection_verified'):
        raise RuntimeError('injection receipt missing verification')
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as mon:
        mon.connect(str(MONITOR))
        mon.settimeout(0.4)
        drain(mon)
        mon.sendall(b'cont\n')
        time.sleep(0.15)
        drain(mon)
    try:
        rc = proc.wait(timeout=60)
        terminated = False
    except subprocess.TimeoutExpired:
        terminated = True
        proc.terminate()
        try:
            rc = proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            rc = proc.wait()
    text = LOG.read_text(errors='replace') if LOG.exists() else ''
    result = {
        'qemu_exit': rc,
        'terminated_after_timeout': terminated,
        'kernel_sha256': hashlib.sha256(Path(KERNEL).read_bytes()).hexdigest(),
        'initrd': INITRD,
        'initrd_sha256': hashlib.sha256(Path(INITRD).read_bytes()).hexdigest(),
        'append': APPEND,
        'machine': 'q35', 'cpu': 'qemu64', 'memory_mib': 2048, 'smp': 4,
        'injection_verified': injection['injection_verified'],
        'found_smp_line': 'found SMP MP-table' in text,
        'no_apic_table_line': 'No APIC-table' in text,
        'completion_seen': 'FERRINUX-INIT: done, requesting orderly shutdown' in text,
        'panic_seen': 'FERRINUX-PANIC-MODEL' in text or 'Kernel panic' in text,
        'log': str(LOG),
    }
    (OUT / 'probe.json').write_text(json.dumps(result, indent=2) + '\n')
    (OUT / 'rust.log.meta').write_text(
        f'# kernel: {KERNEL} ({result["kernel_sha256"]})\n'
        f'# initramfs: {INITRD} ({result["initrd_sha256"]})\n'
        f'# machine=q35 cpu=qemu64 mem=2048M smp=4\n'
        f'# append: {APPEND}\n# qemu_exit={rc} timeout=60s\n'
    )
    print(json.dumps(result, indent=2))
except Exception as exc:
    error = str(exc)
    text = LOG.read_text(errors='replace') if LOG.exists() else ''
    result = {
        'probe_error': error,
        'completion_seen': 'FERRINUX-INIT: done, requesting orderly shutdown' in text,
        'panic_seen': 'FERRINUX-PANIC-MODEL' in text or 'Kernel panic' in text,
        'log': str(LOG),
    }
    (OUT / 'probe.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))
finally:
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    stderr.close()
if error:
    raise SystemExit(1)
