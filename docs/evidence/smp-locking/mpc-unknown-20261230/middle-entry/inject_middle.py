import gdb
import json
import os
from pathlib import Path

OUT = Path(os.environ['MPC_OUT'])
BASE = 0xf66d0
inf = gdb.selected_inferior()
length = int.from_bytes(bytes(inf.read_memory(BASE + 4, 2)), 'little')
if bytes(inf.read_memory(BASE, 4)) != b'PCMP':
    raise RuntimeError('MPC signature mismatch at parser breakpoint')
if length < 44:
    raise RuntimeError(f'invalid MPC length {length}')
table = bytearray(bytes(inf.read_memory(BASE, length)))
original = bytes(table)
sizes = {0: 20, 1: 8, 2: 8, 3: 8, 4: 8}
entries = []
cursor = 44
while cursor < length:
    entry_type = table[cursor]
    size = sizes.get(entry_type)
    if size is None or cursor + size > length:
        raise RuntimeError(f'unexpected original entry at {cursor}: {entry_type:#x}')
    entries.append((cursor, entry_type))
    cursor += size
if not entries:
    raise RuntimeError('MPC has no entries')
unknown_offset, original_type = entries[4]
if unknown_offset != 88:
    raise RuntimeError(f'unexpected middle-entry offset {unknown_offset}')
table[unknown_offset] = 0xff
table[7] = 0
table[7] = (-sum(table)) & 0xff
inf.write_memory(BASE + unknown_offset, b'\xff')
inf.write_memory(BASE + 7, bytes([table[7]]))
after = bytes(inf.read_memory(BASE, length))
if after != table:
    raise RuntimeError('GDB write/read verification failed')
(OUT / 'table-before.bin').write_bytes(original)
(OUT / 'table-after.bin').write_bytes(after)
result = {
    'table_verified': True,
    'mpc_base': hex(BASE),
    'unknown_entry_offset': unknown_offset,
    'original_entry_type': original_type,
    'unknown_entry_type': '0xff',
    'mpc_length': length,
    'modified_checksum': f'{table[7]:#x}',
}
(OUT / 'injection.json').write_text(json.dumps(result, indent=2) + '\n')
print('MPC_INJECTION_VERIFIED', json.dumps(result))
