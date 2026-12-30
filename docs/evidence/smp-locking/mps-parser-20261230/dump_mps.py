#!/usr/bin/env python3
from pathlib import Path
import socket
import subprocess
import time

out = Path('/tmp/opencode/mps-probe')
out.mkdir(parents=True, exist_ok=True)
log = out / 'reference.log'
dump = out / 'bios-0xf6000.bin'
monitor = out / 'monitor.sock'
for p in (log, dump, monitor):
    if p.exists():
        p.unlink()
cmd = [
    '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64',
    '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
    '-kernel', '/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage',
    '-initrd', '/tmp/opencode/initrd-scan-duplicate.cpio',
    '-append', 'console=ttyS0 panic=-1 acpi_apic_instance=3',
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
    '-display', 'none', '-serial', f'file:{log}', '-no-reboot',
    '-monitor', f'unix:{monitor},server=on,wait=off',
]
proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        if log.exists() and 'MPTABLE: APIC at:' in log.read_text(errors='replace'):
            break
        if proc.poll() is not None:
            raise RuntimeError(f'QEMU exited early with {proc.returncode}')
        time.sleep(0.02)
    else:
        raise RuntimeError('timed out waiting for MPS reference output')
    deadline = time.monotonic() + 5
    while not monitor.exists() and time.monotonic() < deadline:
        time.sleep(0.02)
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as sock:
        sock.connect(str(monitor))
        sock.settimeout(0.5)
        def drain():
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
        print('banner', drain().decode(errors='replace'))
        sock.sendall(b'stop\n')
        time.sleep(0.1)
        print('stop', drain().decode(errors='replace'))
        sock.sendall(b'pmemsave 0xf6000 4096 "/tmp/opencode/mps-probe/bios-0xf6000.bin"\n')
        time.sleep(0.2)
        print('pmemsave', drain().decode(errors='replace'))
        sock.sendall(b'quit\n')
        time.sleep(0.1)
        print('quit', drain().decode(errors='replace'))
    proc.wait(timeout=10)
    print('qemu_exit', proc.returncode)
    print('dump_exists', dump.exists(), 'size', dump.stat().st_size if dump.exists() else 0)
finally:
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
