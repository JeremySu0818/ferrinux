import json
import os
import re
import subprocess
import time

QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = os.environ.get('KERNEL', '/tmp/opencode/ferrinux-probe/dist/ferrinux-mb1-x86_64.bin')
PAYLOAD = os.environ.get('PAYLOAD', '/tmp/opencode/ferrinux-probe/rust/target/x86_64-unknown-none/release/ferrinux-x86-64')
INITRD = '/tmp/opencode/ferrinux-smp-repro/halt-initramfs.cpio.gz'
SERIAL = os.environ.get('SERIAL', '/tmp/opencode/ferrinux-smp-repro/qmp-xarray-chain-serial.log')
RCU_STRIDE = 312
RCU_CBLIST = 16
RCU_LEN = 104
XA_NODE_SIZE = 576
XA_RCU_HEAD = 24


def symbol(fragment):
    lines = subprocess.check_output(['nm', '-S', '-n', PAYLOAD], text=True).splitlines()
    matches = []
    for line in lines:
        parts = line.split()
        if len(parts) >= 4 and parts[-1].endswith(fragment):
            matches.append(parts)
    if len(matches) != 1:
        raise RuntimeError(f'symbol {fragment}: expected one match, got {len(matches)}')
    return int(matches[0][0], 16)


RCU_DATA = symbol('G_RCU_DATA')
XA_NODE_POOL = symbol('XA_NODE_POOL')
XA_CALLBACK = symbol('radix_tree_node_rcu_free')
try:
    os.unlink(SERIAL)
except FileNotFoundError:
    pass
cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4,maxcpus=4',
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
        print('event', msg, flush=True)


def hmp(command):
    return send({'execute': 'human-monitor-command', 'arguments': {'command-line': command}})['return']


def values(command):
    text = hmp(command)
    vals = [int(x, 16) for x in re.findall(r'0x[0-9a-fA-F]+', text)]
    if not vals:
        raise RuntimeError(f'no values in HMP response: {text!r}')
    return vals


def read64(address):
    return values(f'xp /1gx {address:#x}')[0]


def chain(cpu):
    base = RCU_DATA + cpu * RCU_STRIDE + RCU_CBLIST
    head = read64(base)
    length = read64(base + RCU_LEN)
    result = []
    seen = set()
    while head and len(result) < 16:
        if head in seen:
            raise RuntimeError(f'callback loop at {head:#x}')
        seen.add(head)
        next_head = read64(head)
        func = read64(head + 8)
        node = head - XA_RCU_HEAD
        node_id = None
        if node >= XA_NODE_POOL and (node - XA_NODE_POOL) % XA_NODE_SIZE == 0:
            node_id = (node - XA_NODE_POOL) // XA_NODE_SIZE
        result.append({'head': head, 'next': next_head, 'func': func, 'node': node, 'node_id': node_id})
        head = next_head
    if head:
        raise RuntimeError(f'callback chain exceeds bound at {head:#x}')
    return {'cpu': cpu, 'length': length, 'head': read64(base), 'callbacks': result}


def compact(chain_value):
    return {
        'cpu': chain_value['cpu'],
        'length': chain_value['length'],
        'head': chain_value['head'],
        'callbacks': [
            {k: v for k, v in cb.items() if k in ('head', 'next', 'func', 'node_id')}
            for cb in chain_value['callbacks']
        ],
    }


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

    before = [chain(cpu) for cpu in range(4)]
    print('before', json.dumps([compact(c) for c in before], sort_keys=True))
    print('device-del', send({'execute': 'device_del', 'arguments': {'id': '/machine/unattached/device[2]'}}))
    time.sleep(5)
    after = [chain(cpu) for cpu in range(4)]
    print('after', json.dumps([compact(c) for c in after], sort_keys=True))
    print('online-mask', hmp(f'xp /2wx {symbol("F21_ONLINE"):#x}'))

    source = before[1]
    destination = after[0]
    identities = [(cb['head'], cb['next'], cb['func'], cb['node_id']) for cb in source['callbacks']]
    migrated = [(cb['head'], cb['next'], cb['func'], cb['node_id']) for cb in destination['callbacks']]
    checks = {
        'source_had_two_real_xarray_callbacks': source['length'] == 2 and len(source['callbacks']) == 2,
        'all_source_callbacks_are_xarray_rcu_free': all(cb['func'] == XA_CALLBACK and cb['node_id'] is not None for cb in source['callbacks']),
        'source_was_cpu1': source['cpu'] == 1,
        'destination_was_initially_empty': before[0]['length'] == 0 and not before[0]['callbacks'],
        'same_callback_identities_migrated_to_cpu0': identities == migrated,
        'destination_has_two_callbacks': destination['length'] == 2 and len(destination['callbacks']) == 2,
        'offline_cpu1_is_empty': after[1]['length'] == 0 and not after[1]['callbacks'],
        'expected_callback_symbol': XA_CALLBACK,
    }
    print('checks', json.dumps(checks, sort_keys=True))
    if not all(value for key, value in checks.items() if key != 'expected_callback_symbol'):
        raise RuntimeError(f'migration check failed: {checks}')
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
