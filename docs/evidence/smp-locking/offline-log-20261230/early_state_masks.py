import json
import os
import re
import select
import subprocess
import time

QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = os.environ['KERNEL']
PAYLOAD = os.environ.get('PAYLOAD', '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64')
REFERENCE = os.environ.get('REFERENCE') == '1'
SERIAL = os.environ['SERIAL']
INITRD = os.environ.get('INITRD', '/tmp/opencode/ferrinux-smp-repro/halt-initramfs.cpio.gz')
APPEND = os.environ.get('APPEND', 'console=ttyS0 panic=-1 nokaslr' if REFERENCE else 'console=ttyS0 panic=-1')


def symbol(fragment):
    image = '/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux' if REFERENCE else PAYLOAD
    lines = subprocess.check_output(['nm', '-S', '-n', image], text=True).splitlines()
    matches = [line.split() for line in lines if line.split() and (line.split()[-1] == fragment if REFERENCE else line.split()[-1].endswith(fragment))]
    if len(matches) != 1:
        raise RuntimeError(f'symbol {fragment}: {len(matches)} matches')
    return int(matches[0][0], 16)


if REFERENCE:
    POSSIBLE = symbol('__cpu_possible_mask')
    PRESENT = symbol('__cpu_present_mask')
    ONLINE = symbol('__cpu_online_mask')
else:
    ONLINE = symbol('F21_ONLINE')
    TOPOLOGY = symbol('F16D3_STATE')
    POSSIBLE = TOPOLOGY + 1064
    PRESENT = TOPOLOGY + 1072

try:
    os.unlink(SERIAL)
except FileNotFoundError:
    pass
p = subprocess.Popen([
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '3,maxcpus=4',
    '-kernel', KERNEL, '-initrd', INITRD, '-append', APPEND,
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04', '-display', 'none',
    '-serial', f'file:{SERIAL}', '-qmp', 'stdio', '-no-reboot',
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


def hmp(command):
    return send({'execute': 'human-monitor-command', 'arguments': {'command-line': command}})


def state(label):
    result = {}
    for name, address in [('possible', POSSIBLE), ('present', PRESENT), ('online', ONLINE)]:
        response = hmp(f'{"x" if REFERENCE else "xp"} /2wx {address:#x}')
        values = re.findall(r'0x[0-9a-fA-F]+', response.get('return', ''))
        if len(values) < 2:
            raise RuntimeError(f'{label} {name}: {response}')
        result[name] = int(values[0], 16) | (int(values[1], 16) << 32)
    print(label, {k: hex(v) for k, v in result.items()}, flush=True)


def drain(seconds):
    end = time.time() + seconds
    while time.time() < end:
        ready, _, _ = select.select([p.stdout], [], [], min(0.2, max(0, end-time.time())))
        if not ready:
            continue
        line = p.stdout.readline()
        if not line:
            return
        print('event-or-response', json.loads(line), flush=True)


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
    print('addresses', {'possible': hex(POSSIBLE), 'present': hex(PRESENT), 'online': hex(ONLINE)}, flush=True)
    state('before')
    print('deleting-before-init', marker, flush=True)
    print('device-del', send({'execute': 'device_del', 'arguments': {'id': '/machine/unattached/device[2]'}}), flush=True)
    drain(2)
    if p.poll() is None:
        state('after-delete')
    else:
        print('guest-exited-before-mask-read', p.returncode, flush=True)
    try:
        if p.poll() is None:
            print('cpus-after-delete', send({'execute': 'query-cpus-fast'}), flush=True)
    except (BrokenPipeError, RuntimeError) as error:
        print('post-delete-query-unavailable', repr(error), flush=True)
    drain(4)
finally:
    try:
        if p.poll() is None:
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
            if any(token in line for token in ('Brought up', 'CPU1', 'hot-added', 'now offline', 'HALT-INIT', 'FERRINUX-INIT', 'PANIC', 'Run /init')):
                print('serial', line.rstrip(), flush=True)
