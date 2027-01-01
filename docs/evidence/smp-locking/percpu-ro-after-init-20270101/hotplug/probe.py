import json
import re
import subprocess
import time
from pathlib import Path

OUT = Path('/tmp/opencode/percpu-ro-after-init-20270101/hotplug')
OUT.mkdir(parents=True, exist_ok=True)
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
PAYLOAD = '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = '/tmp/opencode/percpu-topology-fix/halt-initramfs.cpio.gz'
SERIAL = OUT / 'remove-state-serial.log'
SERIAL.unlink(missing_ok=True)

def symbol(fragment):
    lines = subprocess.check_output(['nm', '-S', '-an', '--defined-only', PAYLOAD], text=True).splitlines()
    matches = [line.split() for line in lines if line.split() and line.split()[-1].endswith(fragment)]
    if len(matches) != 1:
        raise RuntimeError(f'symbol {fragment}: {len(matches)} matches')
    return int(matches[0][0], 16)

STATE = symbol('F16D3_STATE')
PERCPU = symbol('MB18F_PERCPU_STATE')
OFFSETS = symbol('__per_cpu_offset')
APIC_TEMPLATE = symbol('MB18F_X86_CPU_TO_APICID')
ACPI_TEMPLATE = symbol('MB18F_X86_CPU_TO_ACPIID')
ONLINE = symbol('F21_ONLINE')
POSSIBLE = STATE + 1064
PRESENT = STATE + 1072
print('addresses', {k: hex(v) for k, v in {
    'state': STATE, 'percpu': PERCPU, 'offsets': OFFSETS,
    'apic_template': APIC_TEMPLATE, 'acpi_template': ACPI_TEMPLATE,
    'online': ONLINE,
}.items()}, flush=True)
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

def mask(addr):
    response = hmp(f'xp /2wx {addr:#x}')
    values = re.findall(r'0x[0-9a-fA-F]+', response.get('return', ''))
    if len(values) < 2:
        raise RuntimeError(f'mask {addr:#x}: {response}')
    return int(values[0], 16) | (int(values[1], 16) << 32)

def state(label):
    persistent = [u32(STATE + 4 * cpu) for cpu in range(4)]
    early_apic = [u32(STATE + 256 + 4 * cpu) for cpu in range(4)]
    early_acpi = [u32(STATE + 512 + 4 * cpu) for cpu in range(4)]
    published_apic = []
    published_acpi = []
    for cpu in range(4):
        offset = u64(OFFSETS + 8 * cpu)
        published_apic.append(u32(APIC_TEMPLATE + offset))
        published_acpi.append(u32(ACPI_TEMPLATE + offset))
    result = {
        'persistent': [hex(x) for x in persistent],
        'early_apic': [hex(x) for x in early_apic],
        'early_acpi': [hex(x) for x in early_acpi],
        'published_apic': [hex(x) for x in published_apic],
        'published_acpi': [hex(x) for x in published_acpi],
        'possible': hex(mask(POSSIBLE)),
        'present': hex(mask(PRESENT)),
        'online': hex(mask(ONLINE)),
    }
    print(label, json.dumps(result, sort_keys=True), flush=True)
    return result

try:
    print('greeting', p.stdout.readline().strip(), flush=True)
    print('capabilities', send({'execute': 'qmp_capabilities'}), flush=True)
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
    print('device-del', send({'execute': 'device_del', 'arguments': {'id': '/machine/unattached/device[3]'}}), flush=True)
    time.sleep(2)
    after = state('after-delete')
    assert before['persistent'] == after['persistent']
    assert before['early_apic'] == after['early_apic']
    assert before['early_acpi'] == after['early_acpi']
    assert after['published_apic'][2] == '0xffffffff'
    assert after['published_acpi'][2] == before['published_acpi'][2]
    assert before['possible'] == before['present'] == before['online'] == '0xf'
    assert after['possible'] == '0xf'
    assert after['present'] == after['online'] == '0xb'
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
    print('qemu-rc', p.returncode, flush=True)
    print('qemu-stderr', p.stderr.read(), flush=True)
    if SERIAL.exists():
        for line in SERIAL.read_text(errors='replace').splitlines():
            if any(token in line for token in ('HALT-INIT', 'PANIC', 'offline', 'hot-added')):
                print('serial', line, flush=True)
