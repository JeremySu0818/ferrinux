#!/usr/bin/env python3
"""Reset-paused breakpoint injection for the late MPC unknown-entry dump."""
from pathlib import Path
import hashlib
import os
import json
import socket
import subprocess
import time

OUT = Path('/tmp/opencode/mpc-page-pc-rust')
os.environ['MPC_OUT'] = str(OUT)
OUT.mkdir(parents=True, exist_ok=True)
for name in ('rust.log', 'monitor.sock', 'gdb.sock', 'injection.json', 'probe.json', 'table-before.bin', 'table-after.bin', 'mpf-before.bin', 'mpf-after.bin'):
    (OUT / name).unlink(missing_ok=True)
LOG = OUT / 'rust.log'
MONITOR = OUT / 'monitor.sock'
GDB = OUT / 'gdb.sock'
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
ELF = '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = '/home/jeremy/ferrinux/docs/evidence/smp-locking/late-mpc-20261230/noioapic-all-enabled.cpio'
APPEND = 'console=ttyS0 panic=-1 nokaslr'
nm = subprocess.check_output(['nm', '-n', ELF], text=True)
MPPARSE = None
for line in nm.splitlines():
    fields = line.split()
    if len(fields) >= 3 and 'f16e_parse_mpc_table' in fields[2]:
        MPPARSE = int(fields[0], 16)
        break
if MPPARSE is None:
    raise RuntimeError('Rust MPC parser symbol not found')
cmd = [
    QEMU, '-machine', 'pc', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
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
        'gdb', '-q', '-batch',
        '-ex', 'file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64',
        '-ex', f'target remote {GDB}',
        *sum((['-ex', command] for command in commands), []),
    ], text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=30)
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
        f'hbreak *{MPPARSE:#x}',
        'continue',
        'maintenance packet Qqemu.PhyMemMode:1',
        'source /tmp/opencode/mpc_inject_page.py',
        'delete',
        'detach',
    ])
    if 'Cannot access memory' in output or 'Error' in output:
        raise RuntimeError(f'breakpoint/GDB failed: {output}')
    injection = json.loads((OUT / 'injection.json').read_text())
    if not injection.get('table_verified'):
        raise RuntimeError('injection was not verified')
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as mon:
        mon.connect(str(MONITOR))
        mon.settimeout(0.4)
        drain(mon)
        mon.sendall(b'cont\n')
        time.sleep(0.15)
        drain(mon)
    try:
        rc = proc.wait(timeout=30)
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
        'initrd': INITRD,
        'append': APPEND,
        'smp': 4, 'machine': 'pc',
        'breakpoint': hex(MPPARSE),
        'physical_mode_verified': True,
        'gdb_dump_verified': True,
        **injection,
        'dump_seen': 'Your mptable is wrong, contact your HW vendor!' in text,
        'completion_seen': 'FERRINUX-INIT: done, requesting orderly shutdown' in text,
        'panic_model': 'FERRINUX-PANIC-MODEL' in text,
        'mps_dump_panic': 'mps-dump' in text,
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
