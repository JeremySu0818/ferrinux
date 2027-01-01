import json
import os
import re
import subprocess
import time
from pathlib import Path

OUT = Path('/tmp/opencode/percpu-topology-final2')
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
INITRD = '/tmp/opencode/percpu-topology-fix/halt-initramfs.cpio.gz'
SERIAL = OUT / 'remove-state-serial.log'
SERIAL.unlink(missing_ok=True)
STATE = 0x11BBEC0
PERCPU = 0x13C8B28
APIC_TEMPLATE = 0x12B9094
ACPI_TEMPLATE = 0x12B9090
cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
    '-kernel', KERNEL, '-initrd', INITRD, '-append', 'console=ttyS0 panic=-1',
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04', '-display', 'none',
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

def hmp(command):
    return send({'execute': 'human-monitor-command', 'arguments': {'command-line': command}})

def read_int(addr, width):
    response = hmp(f'xp /1{width}x {addr:#x}')
    values = re.findall(r'0x[0-9a-fA-F]+', response.get('return', ''))
    if not values:
        raise RuntimeError(f'read {addr:#x}: {response}')
    return int(values[-1], 16)

def u32(addr):
    return read_int(addr, 'w')

def u64(addr):
    return read_int(addr, 'g')

def state(label):
    delta = u64(PERCPU + 784)
    persistent = [u32(STATE + 4 * cpu) for cpu in range(4)]
    early_apic = [u32(STATE + 256 + 4 * cpu) for cpu in range(4)]
    early_acpi = [u32(STATE + 512 + 4 * cpu) for cpu in range(4)]
    published_apic = []
    published_acpi = []
    for cpu in range(4):
        unit_off = u64(PERCPU + 8 * cpu)
        published_apic.append(u32(APIC_TEMPLATE + delta + unit_off))
        published_acpi.append(u32(ACPI_TEMPLATE + delta + unit_off))
    result = {
        'persistent': [hex(x) for x in persistent],
        'early_apic': [hex(x) for x in early_apic],
        'early_acpi': [hex(x) for x in early_acpi],
        'published_apic': [hex(x) for x in published_apic],
        'published_acpi': [hex(x) for x in published_acpi],
    }
    print(label, json.dumps(result, sort_keys=True), flush=True)
    return result

try:
    print('greeting', p.stdout.readline().strip())
    print('capabilities', send({'execute': 'qmp_capabilities'}))
    deadline = time.time() + 60
    while time.time() < deadline:
        if SERIAL.exists() and 'HALT-INIT: ready' in SERIAL.read_text(errors='replace'):
            break
        if p.poll() is not None:
            raise RuntimeError(f'QEMU exited {p.returncode}: {p.stderr.read()}')
        time.sleep(0.1)
    else:
        raise RuntimeError('guest did not reach halt marker')
    before = state('before')
    print('device-del', send({'execute': 'device_del', 'arguments': {'id': '/machine/unattached/device[3]'}}))
    time.sleep(2)
    after = state('after-delete')
    assert before['persistent'] == after['persistent']
    assert before['early_apic'] == after['early_apic']
    assert before['early_acpi'] == after['early_acpi']
    assert after['published_apic'][2] == '0xffffffff'
    assert after['published_acpi'][2] == before['published_acpi'][2]
    print('STATE_ASSERTIONS_PASS', flush=True)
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
    if SERIAL.exists():
        for line in SERIAL.read_text(errors='replace').splitlines():
            if any(token in line for token in ('HALT-INIT', 'PANIC', 'offline', 'hot-added')):
                print('serial', line)
