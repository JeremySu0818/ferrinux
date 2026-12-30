import gdb
import json
import os
from pathlib import Path

OUT = Path(os.environ.get('MPC_DEFAULT_OUT', '/tmp/opencode/mpc-noirq-reference'))
MPF = 0xf66c0
inf = gdb.selected_inferior()
mpf = bytes(inf.read_memory(MPF, 16))
if mpf[:4] != b'_MP_' or sum(mpf) & 0xff or mpf[11] != 0:
    raise RuntimeError('unexpected original MPF')
physptr = int.from_bytes(mpf[4:8], 'little')
header = bytes(inf.read_memory(physptr, 6))
if header[:4] != b'PCMP':
    raise RuntimeError('MPC signature mismatch')
length = int.from_bytes(header[4:6], 'little')
if length < 44:
    raise RuntimeError(f'invalid MPC length {length}')
original = bytes(inf.read_memory(physptr, length))
table = bytearray(original)
sizes = {0: 20, 1: 8, 2: 8, 3: 8, 4: 8}
cursor = 44
changed = 0
while cursor < length:
    entry_type = table[cursor]
    size = sizes.get(entry_type)
    if size is None or cursor + size > length:
        raise RuntimeError(f'unexpected entry at {cursor}: {entry_type:#x}')
    if entry_type == 3:
        table[cursor] = 4
        changed += 1
    cursor += size
if cursor != length or changed == 0:
    raise RuntimeError('fixture did not contain a complete IRQ-entry sequence')
table[7] = 0
table[7] = (-sum(table)) & 0xff
inf.write_memory(physptr, bytes(table))
after = bytes(inf.read_memory(physptr, length))
if after != bytes(table) or sum(after) & 0xff:
    raise RuntimeError('MPC write/read/checksum verification failed')
(OUT / 'table-before.bin').write_bytes(original)
(OUT / 'table-after.bin').write_bytes(after)
result = {
    'noirq_verified': True,
    'mpc_base': hex(physptr),
    'mpc_length': length,
    'changed_entries': changed,
    'modified_checksum': f'{after[7]:#x}',
}
(OUT / 'injection.json').write_text(json.dumps(result, indent=2) + '\n')
print('NOIRQ_INJECTION_VERIFIED', json.dumps(result))
