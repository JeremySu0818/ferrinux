import gdb
import json
import os
from pathlib import Path

OUT = Path(os.environ['MPC_OUT'])
length = int(os.environ.get('MPC_LENGTH', '208'))
fault = os.environ.get('MPC_FAULT', 'none')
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
    raise RuntimeError(f'unsupported test length {length}')
original = bytes(inf.read_memory(physptr, original_length))
table = bytearray(original)
table[4:6] = length.to_bytes(2, 'little')
if fault == 'bad_signature':
    table[0] = ord('X')
elif fault == 'bad_spec':
    table[6] = 2
elif fault == 'null_lapic':
    table[36:40] = bytes(4)
elif fault not in ('none', 'bad_checksum'):
    raise RuntimeError(f'unknown fault {fault}')
table[7] = 0
table[7] = (-sum(table[:length])) & 0xff
if fault == 'bad_checksum':
    table[8] ^= 1
inf.write_memory(physptr, bytes(table))
after = bytes(inf.read_memory(physptr, original_length))
if after != bytes(table):
    raise RuntimeError('fault write/read verification failed')
checksum = sum(after[:length]) & 0xff
if fault == 'bad_checksum':
    if checksum == 0:
        raise RuntimeError('bad-checksum fixture unexpectedly has zero checksum')
elif checksum != 0:
    raise RuntimeError('fault fixture checksum was not repaired')
(OUT / 'table-before.bin').write_bytes(original)
(OUT / 'table-after.bin').write_bytes(after)
result = {
    'extent_verified': True,
    'fault': fault,
    'mpc_base': hex(physptr),
    'original_length': original_length,
    'mpc_length': length,
    'declared_checksum': checksum,
}
(OUT / 'injection.json').write_text(json.dumps(result, indent=2) + '\n')
print('FAULT_INJECTION_VERIFIED', json.dumps(result))
