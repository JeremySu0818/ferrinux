import json
import os
import subprocess
import time

QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = os.environ['KERNEL']
SERIAL = os.environ.get('SERIAL', '/tmp/opencode/ferrinux-smp-repro/dump-madt-serial.log')
try:
    os.unlink(SERIAL)
except FileNotFoundError:
    pass
cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '3,maxcpus=4',
    '-kernel', KERNEL, '-initrd', '/tmp/opencode/ferrinux-smp-repro/halt-initramfs.cpio.gz',
    '-append', 'console=ttyS0 panic=-1', '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
    '-display', 'none', '-serial', f'file:{SERIAL}', '-qmp', 'stdio', '-no-reboot',
]
p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                     stderr=subprocess.PIPE, text=True, bufsize=1)

def send(obj):
    p.stdin.write(json.dumps(obj) + '\n')
    p.stdin.flush()
    while True:
        line = p.stdout.readline()
        if not line:
            raise RuntimeError(p.stderr.read())
        msg = json.loads(line)
        if 'return' in msg or 'error' in msg:
            return msg

try:
    print('greeting', p.stdout.readline().strip())
    print('capabilities', send({'execute': 'qmp_capabilities'}))
    deadline = time.time() + 60
    while time.time() < deadline:
        text = open(SERIAL, errors='replace').read() if os.path.exists(SERIAL) else ''
        if 'HALT-INIT: ready' in text or 'FERRINUX-PANIC-MODEL' in text:
            break
        if p.poll() is not None:
            raise RuntimeError(f'QEMU exited {p.returncode}: {p.stderr.read()}')
        time.sleep(0.1)
    else:
        raise RuntimeError('no boot marker')
    print('marker', [line for line in open(SERIAL, errors='replace').read().splitlines()
                     if 'HALT-INIT' in line or 'PANIC-MODEL' in line or 'Allowing' in line])
    print('madt', send({'execute': 'human-monitor-command', 'arguments': {
        'command-line': 'xp /144bx 0x7ffe2330'
    }}))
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
