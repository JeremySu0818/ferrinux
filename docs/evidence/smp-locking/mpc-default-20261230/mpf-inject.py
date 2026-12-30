import gdb
import json
import os
from pathlib import Path

OUT = Path(os.environ.get('MPC_DEFAULT_OUT', '/tmp/opencode/mpc-default-reference'))
MPF = 0xf66c0
FEATURE1 = int(os.environ.get('MPC_DEFAULT_FEATURE', '1'))
inf = gdb.selected_inferior()
original = bytes(inf.read_memory(MPF, 16))
if original[:4] != b'_MP_':
    raise RuntimeError(f'MPF signature mismatch at {MPF:#x}: {original!r}')
if sum(original) & 0xff:
    raise RuntimeError('original MPF checksum is nonzero')
if original[11] != 0:
    raise RuntimeError(f'unexpected original feature1 {original[11]:#x}')
physptr = int.from_bytes(original[4:8], 'little')
if physptr == 0:
    raise RuntimeError('original MPF has no MPC physptr')
mpc = bytes(inf.read_memory(physptr, 6))
if mpc[:4] != b'PCMP':
    raise RuntimeError(f'MPC signature mismatch at {physptr:#x}: {mpc!r}')
length = int.from_bytes(mpc[4:6], 'little')
if length < 44:
    raise RuntimeError(f'invalid MPC length {length}')
modified = bytearray(original)
modified[10] = 0
modified[11] = FEATURE1
modified[10] = (-sum(modified)) & 0xff
inf.write_memory(MPF + 10, bytes(modified[10:12]))
after = bytes(inf.read_memory(MPF, 16))
if after != bytes(modified):
    raise RuntimeError('GDB MPF write/read verification failed')
if sum(after) & 0xff:
    raise RuntimeError('modified MPF checksum is nonzero')
(OUT / 'mpf-before.bin').write_bytes(original)
(OUT / 'mpf-after.bin').write_bytes(after)
result = {
    'mpf_verified': True,
    'mpf_base': hex(MPF),
    'feature1': FEATURE1,
    'modified_checksum': f'{after[10]:#x}',
    'mpc_base': hex(physptr),
    'mpc_length': length,
    'original_mpf': original.hex(),
    'modified_mpf': after.hex(),
}
(OUT / 'injection.json').write_text(json.dumps(result, indent=2) + '\n')
print('MPF_INJECTION_VERIFIED', json.dumps(result))
