import gdb
import json
import os
from pathlib import Path

OUT = Path(os.environ['MPC_OUT'])
length = int(os.environ['MPC_LENGTH'])
inf = gdb.selected_inferior()
mpf = bytes(inf.read_memory(0xf66c0, 16))
if mpf[:4] != b'_MP_' or sum(mpf) & 0xff or mpf[11] != 0:
    raise RuntimeError('unexpected original MPF')
physptr = int.from_bytes(mpf[4:8], 'little')
header = bytes(inf.read_memory(physptr, 6))
if header[:4] != b'PCMP':
    raise RuntimeError('MPC signature mismatch')
original_length = int.from_bytes(header[4:6], 'little')
if not 8 <= length <= original_length:
    raise RuntimeError(f'unsupported test length {length} (original {original_length})')
original = bytes(inf.read_memory(physptr, original_length))
table = bytearray(original)
table[4:6] = length.to_bytes(2, 'little')
table[7] = 0
table[7] = (-sum(table[:length])) & 0xff
inf.write_memory(physptr + 4, bytes(table[4:6]))
inf.write_memory(physptr + 7, bytes([table[7]]))
after = bytes(inf.read_memory(physptr, original_length))
expected = bytearray(original)
expected[4:6] = length.to_bytes(2, 'little')
expected[7] = table[7]
if after != bytes(expected) or sum(after[:length]) & 0xff:
    raise RuntimeError('extent write/read/checksum verification failed')
(OUT / 'table-before.bin').write_bytes(original)
(OUT / 'table-after.bin').write_bytes(after)
result = {
    'extent_verified': True,
    'mpc_base': hex(physptr),
    'original_length': original_length,
    'mpc_length': length,
    'modified_checksum': f'{after[7]:#x}',
}
(OUT / 'injection.json').write_text(json.dumps(result, indent=2) + '\n')
print('EXTENT_INJECTION_VERIFIED', json.dumps(result))
