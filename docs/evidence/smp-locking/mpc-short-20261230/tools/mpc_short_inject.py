import gdb
import json
import os
from pathlib import Path

OUT = Path(os.environ.get('MPC_DEFAULT_OUT', '/tmp/opencode/mpc-short-reference'))
MPF = 0xf66c0
inf = gdb.selected_inferior()
mpf = bytes(inf.read_memory(MPF, 16))
if mpf[:4] != b'_MP_' or sum(mpf) & 0xff or mpf[11] != 0:
    raise RuntimeError('unexpected original MPF')
physptr = int.from_bytes(mpf[4:8], 'little')
header = bytes(inf.read_memory(physptr, 6))
if header[:4] != b'PCMP':
    raise RuntimeError('MPC signature mismatch')
original_length = int.from_bytes(header[4:6], 'little')
if original_length < 44:
    raise RuntimeError('original MPC is already short')
original = bytes(inf.read_memory(physptr, original_length))
table = bytearray(original)
new_length = 40
table[4:6] = new_length.to_bytes(2, 'little')
table[7] = 0
table[7] = (-sum(table[:new_length])) & 0xff
inf.write_memory(physptr + 4, bytes(table[4:6]))
inf.write_memory(physptr + 7, bytes([table[7]]))
after = bytes(inf.read_memory(physptr, original_length))
expected = bytearray(original)
expected[4:6] = new_length.to_bytes(2, 'little')
expected[7] = table[7]
if after != bytes(expected) or sum(after[:new_length]) & 0xff:
    raise RuntimeError('short MPC write/read/checksum verification failed')
(OUT / 'table-before.bin').write_bytes(original)
(OUT / 'table-after.bin').write_bytes(after)
result = {
    'short_verified': True,
    'mpc_base': hex(physptr),
    'original_length': original_length,
    'mpc_length': new_length,
    'modified_checksum': f'{after[7]:#x}',
}
(OUT / 'injection.json').write_text(json.dumps(result, indent=2) + '\n')
print('SHORT_INJECTION_VERIFIED', json.dumps(result))
