import json
import os
import select
import subprocess
import time

QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = os.environ['KERNEL']
REFERENCE = os.environ.get('REFERENCE') == '1'
SERIAL = os.environ['SERIAL']
try:
    os.unlink(SERIAL)
except FileNotFoundError:
    pass
append = 'console=ttyS0 panic=-1 nokaslr' if REFERENCE else 'console=ttyS0 panic=-1'
p = subprocess.Popen([
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048',
    '-smp', '3,maxcpus=4', '-kernel', KERNEL,
    '-initrd', '/home/jeremy/ferrinux-ref/initramfs-test.cpio.gz',
    '-append', append, '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
    '-display', 'none', '-serial', f'file:{SERIAL}', '-qmp', 'stdio', '-no-reboot',
], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
   text=True, bufsize=1)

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

def drain(seconds):
    end = time.time() + seconds
    while time.time() < end:
        ready, _, _ = select.select([p.stdout], [], [], min(0.2, end-time.time()))
        if not ready:
            continue
        line = p.stdout.readline()
        if not line:
            return
        msg = json.loads(line)
        print('event-or-response', msg, flush=True)

try:
    print('greeting', p.stdout.readline().strip(), flush=True)
    print('capabilities', send({'execute': 'qmp_capabilities'}), flush=True)
    deadline = time.time() + 60
    marker = 'smp: Brought up 1 node, 3 CPUs'
    while time.time() < deadline:
        if os.path.exists(SERIAL) and marker in open(SERIAL, errors='replace').read():
            break
        if p.poll() is not None:
            raise RuntimeError(f'QEMU exited {p.returncode}: {p.stderr.read()}')
        time.sleep(0.05)
    else:
        raise RuntimeError('SMP marker not reached')
    print('deleting-before-init', marker, flush=True)
    print('device-del', send({'execute': 'device_del', 'arguments': {
        'id': '/machine/unattached/device[2]',
    }}), flush=True)
    drain(4)
    try:
        if p.poll() is None:
            print('cpus-after-delete', send({'execute': 'query-cpus-fast'}), flush=True)
        else:
            print('guest-exited-before-query', p.returncode, flush=True)
    except (BrokenPipeError, RuntimeError) as error:
        print('post-delete-query-unavailable', repr(error), flush=True)
    drain(4)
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
    print('qemu-rc', p.returncode, flush=True)
    print('qemu-stderr', p.stderr.read(), flush=True)
    if os.path.exists(SERIAL):
        for line in open(SERIAL, errors='replace'):
            if any(token in line for token in (
                'Brought up', 'CPU1', 'hot-added', 'now offline', 'HALT-INIT',
                'FERRINUX-INIT', 'PANIC', 'Run /init',
            )):
                print('serial', line.rstrip(), flush=True)
