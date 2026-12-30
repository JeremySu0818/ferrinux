import json
import os
import subprocess
import time

QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = os.environ['KERNEL']
SMP = os.environ.get('SMP', '4,maxcpus=4')
SERIAL = os.environ.get('SERIAL', '/tmp/opencode/ferrinux-smp-repro/qmp-remove-readd-serial.log')
try:
    os.unlink(SERIAL)
except FileNotFoundError:
    pass
p = subprocess.Popen([
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', SMP,
    '-kernel', KERNEL, '-initrd', '/tmp/opencode/ferrinux-smp-repro/halt-initramfs.cpio.gz',
    '-append', 'console=ttyS0 panic=-1', '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
    '-display', 'none', '-serial', f'file:{SERIAL}', '-qmp', 'stdio', '-no-reboot',
], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, bufsize=1)

def send(obj):
    p.stdin.write(json.dumps(obj) + '\n')
    p.stdin.flush()
    while True:
        line = p.stdout.readline()
        if not line:
            raise RuntimeError(f'QMP closed: {p.stderr.read()}')
        msg = json.loads(line)
        if 'return' in msg or 'error' in msg:
            return msg
        print('event', msg, flush=True)

try:
    print('greeting', p.stdout.readline().strip())
    print('capabilities', send({'execute': 'qmp_capabilities'}))
    deadline = time.time() + 60
    while time.time() < deadline:
        if os.path.exists(SERIAL) and 'HALT-INIT: ready' in open(SERIAL, errors='replace').read():
            break
        if p.poll() is not None:
            raise RuntimeError(f'QEMU exited {p.returncode}: {p.stderr.read()}')
        time.sleep(0.1)
    else:
        raise RuntimeError('no boot marker')
    print('device-del', send({'execute': 'device_del', 'arguments': {'id': '/machine/unattached/device[2]'}}))
    time.sleep(5)
    print('after-del', send({'execute': 'query-cpus-fast'}))
    print('device-add', send({'execute': 'device_add', 'arguments': {
        'driver': 'qemu64-x86_64-cpu', 'id': 'cpu-new', 'core-id': 1,
        'thread-id': 0, 'socket-id': 0,
    }}))
    time.sleep(5)
    print('after-add', send({'execute': 'query-cpus-fast'}))
finally:
    try:
        send({'execute': 'quit'})
    except Exception:
        pass
    try:
        p.wait(timeout=5)
    except subprocess.TimeoutExpired:
        p.kill()
        p.wait()
    print('qemu-rc', p.returncode)
    print('qemu-stderr', p.stderr.read())
    if os.path.exists(SERIAL):
        for line in open(SERIAL, errors='replace'):
            if any(token in line for token in ('ACPI:', 'CPU', 'lapic', 'HALT', 'PANIC', 'offline')):
                print('serial', line.rstrip())
