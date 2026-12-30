#!/usr/bin/env python3
"""Inject a default MPS configuration into the Rust payload before MPS scan."""
from pathlib import Path
import hashlib
import json
import os
import socket
import subprocess
import time

OUT = Path(os.environ.get('MPC_DEFAULT_OUT', '/tmp/opencode/mpc-default-rust'))
OUT.mkdir(parents=True, exist_ok=True)
for name in ('rust.log', 'monitor.sock', 'gdb.sock', 'injection.json', 'probe.json', 'mpf-before.bin', 'mpf-after.bin'):
    (OUT / name).unlink(missing_ok=True)
LOG = OUT / 'rust.log'
MONITOR = OUT / 'monitor.sock'
GDB = OUT / 'gdb.sock'
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
ELF = '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = '/home/jeremy/ferrinux/docs/evidence/smp-locking/late-mpc-20261230/noioapic-all-enabled.cpio'
APPEND = 'console=ttyS0 panic=-1 nokaslr'
FEATURE1 = int(os.environ.get('MPC_DEFAULT_FEATURE', '1'))
os.environ['MPC_DEFAULT_OUT'] = str(OUT)
os.environ['MPC_DEFAULT_FEATURE'] = str(FEATURE1)
nm = subprocess.check_output(['nm', '-n', ELF], text=True)
breakpoint = None
for line in nm.splitlines():
    fields = line.split()
    if len(fields) >= 3 and 'f16e_smp_scan_config' in fields[2]:
        breakpoint = int(fields[0], 16)
        break
if breakpoint is None:
    raise RuntimeError('f16e_smp_scan_config symbol not found')
cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
    '-kernel', KERNEL, '-initrd', INITRD, '-append', APPEND,
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
    '-display', 'none', '-serial', f'file:{LOG}', '-no-reboot', '-S',
    '-monitor', f'unix:{MONITOR},server=on,wait=off',
    '-gdb', f'unix:{GDB},server=on,wait=off',
]
stderr_file = (OUT / 'qemu-stderr.log').open('w')
proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=stderr_file)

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

def gdb(commands):
    result = subprocess.run([
        'gdb', '-q', '-batch', '-ex', f'file {ELF}', '-ex', f'target remote {GDB}',
        *sum((['-ex', command] for command in commands), []),
    ], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=45,
       env=os.environ.copy())
    print(result.stdout)
    if result.returncode != 0:
        raise RuntimeError(f'GDB failed with {result.returncode}')
    return result.stdout

try:
    deadline = time.monotonic() + 5
    while (not MONITOR.exists() or not GDB.exists()) and time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f'QEMU exited early: {proc.returncode}')
        time.sleep(0.01)
    if not MONITOR.exists() or not GDB.exists():
        raise RuntimeError('timeout waiting for QEMU sockets')
    output = gdb([
        f'hbreak *{breakpoint:#x}', 'continue',
        'maintenance packet Qqemu.PhyMemMode:1',
        'source /tmp/opencode/mpc_default_inject.py', 'delete', 'detach',
    ])
    if 'Cannot access memory' in output or 'Error' in output:
        raise RuntimeError(f'breakpoint/GDB failed: {output}')
    injection = json.loads((OUT / 'injection.json').read_text())
    if injection.get('feature1') != FEATURE1 or not injection.get('mpf_verified'):
        raise RuntimeError('MPF injection was not verified')
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as mon:
        mon.connect(str(MONITOR))
        mon.settimeout(0.4)
        drain(mon)
        mon.sendall(b'cont\n')
        time.sleep(0.15)
        drain(mon)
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
        'initrd': INITRD, 'append': APPEND, 'smp': 4,
        'breakpoint': hex(breakpoint), 'physical_mode_verified': True,
        'gdb_dump_verified': True, **injection,
        'default_line_seen': f'Default MP configuration #{FEATURE1}' in text,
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
    stderr_file.close()
