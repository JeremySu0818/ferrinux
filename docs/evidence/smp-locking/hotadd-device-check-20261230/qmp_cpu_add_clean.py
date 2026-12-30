import json
import os
import subprocess
import time

QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = os.environ.get(
    'KERNEL',
    '/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage',
)
SMP = os.environ.get('SMP', '3,maxcpus=4')
CORE = os.environ.get('CORE_ID', '3')
SERIAL = os.environ.get('SERIAL', '/tmp/opencode/ferrinux-smp-repro/qmp-cpu-add-clean-serial.log')
PAYLOAD = os.environ.get('PAYLOAD', '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64')

def symbol(fragment):
    lines = subprocess.check_output(['nm', '-S', '-n', PAYLOAD], text=True).splitlines()
    matches = [line.split() for line in lines if fragment in line.split()[-1]]
    if len(matches) != 1:
        raise RuntimeError(f'symbol {fragment}: {len(matches)} matches')
    return int(matches[0][0], 16)

ONLINE = symbol('F21_ONLINE')
TOPOLOGY = symbol('F16D3_STATE')
HOTPLUG = symbol('F13_HOTPLUG')
try:
    os.unlink(SERIAL)
except FileNotFoundError:
    pass
cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', SMP,
    '-kernel', KERNEL, '-initrd', '/tmp/opencode/ferrinux-smp-repro/halt-initramfs.cpio.gz',
    '-append', 'console=ttyS0 panic=-1', '-device',
    'isa-debug-exit,iobase=0x501,iosize=0x04', '-display', 'none',
    '-serial', f'file:{SERIAL}', '-qmp', 'stdio', '-no-reboot',
]
p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                     stderr=subprocess.PIPE, text=True, bufsize=1)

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

def hmp(command):
    return send({'execute': 'human-monitor-command', 'arguments': {'command-line': command}})

def state(prefix):
    for label, command in [
        ('online', f'xp /2wx {ONLINE:#x}'),
        ('possible', f'xp /2wx {TOPOLOGY + 1064:#x}'),
        ('present', f'xp /2wx {TOPOLOGY + 1072:#x}'),
        ('hotplug-count', f'xp /2wx {HOTPLUG + 1568:#x}'),
        ('cpu3-arch', f'xp /2wx {HOTPLUG + 3 * 24:#x}'),
        ('cpu3-flags', f'xp /8bx {HOTPLUG + 3 * 24 + 16:#x}'),
    ]:
        print(prefix + '-' + label, hmp(command))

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
        raise RuntimeError('guest did not reach halt marker')
    state('state-before')
    print('hotpluggable-before', send({'execute': 'query-hotpluggable-cpus'}))
    print('device-add', send({'execute': 'device_add', 'arguments': {
        'driver': 'qemu64-x86_64-cpu', 'id': 'cpu-new',
        'core-id': int(CORE), 'thread-id': 0, 'socket-id': 0,
    }}))
    time.sleep(5)
    print('cpus-after-add', send({'execute': 'query-cpus-fast'}))
    print('hotpluggable-after-add', send({'execute': 'query-hotpluggable-cpus'}))
    state('state-after')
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
        text = open(SERIAL, errors='replace').read()
        for line in text.splitlines():
            if any(token in line for token in (
                'ACPI:', 'CPU topo:', 'smp: Brought up', 'hot-added', 'lapic',
                'HALT-INIT', 'FERRINUX-PANIC',
            )):
                print('serial', line)
