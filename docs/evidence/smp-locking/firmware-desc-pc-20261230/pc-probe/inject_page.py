import gdb
import json
import os
from pathlib import Path

OUT = Path(os.environ['MPC_OUT'])
ORIGINAL = 0xf66d0
NEW = 0xf6ff0
MPF = 0xf66c0
inf = gdb.selected_inferior()
length = int.from_bytes(bytes(inf.read_memory(ORIGINAL + 4, 2)), 'little')
if bytes(inf.read_memory(ORIGINAL, 4)) != b'PCMP':
    raise RuntimeError('original MPC signature mismatch')
if length < 44 or NEW + length > 0x100000:
    raise RuntimeError(f'unsafe relocation lengths: {length:#x}')
if NEW & 0xfff != 0xff0 or NEW + length <= 0xf7000:
    raise RuntimeError('relocation does not cross the intended page boundary')
original_table = bytes(inf.read_memory(ORIGINAL, length))
original_mpf = bytes(inf.read_memory(MPF, 16))
if original_mpf[:4] != b'_MP_' or sum(original_mpf) & 0xff:
    raise RuntimeError('original MPF is invalid')
if int.from_bytes(original_mpf[4:8], 'little') != ORIGINAL:
    raise RuntimeError('original MPF does not point at the original table')
modified_mpf = bytearray(original_mpf)
modified_mpf[4:8] = NEW.to_bytes(4, 'little')
modified_mpf[10] = 0
modified_mpf[10] = (-sum(modified_mpf)) & 0xff
inf.write_memory(NEW, original_table)
inf.write_memory(MPF + 4, bytes(modified_mpf[4:8]))
inf.write_memory(MPF + 10, bytes(modified_mpf[10:11]))
after_table = bytes(inf.read_memory(NEW, length))
after_mpf = bytes(inf.read_memory(MPF, 16))
if after_table != original_table or after_mpf != bytes(modified_mpf):
    raise RuntimeError('relocation readback failed')
if sum(after_table) & 0xff or sum(after_mpf) & 0xff:
    raise RuntimeError('relocated table or MPF checksum is nonzero')
(OUT / 'table-before.bin').write_bytes(original_table)
(OUT / 'table-after.bin').write_bytes(after_table)
(OUT / 'mpf-before.bin').write_bytes(original_mpf)
(OUT / 'mpf-after.bin').write_bytes(after_mpf)
result = {
    'table_verified': True,
    'original_mpc_base': hex(ORIGINAL),
    'relocated_mpc_base': hex(NEW),
    'mpc_length': length,
    'page_boundary_crossed': True,
    'bios_cover_covers_relocation': NEW + length <= 0x100000,
    'original_mpf': original_mpf.hex(),
    'modified_mpf': after_mpf.hex(),
    'modified_checksum': f'{after_table[7]:#x}',
}
(OUT / 'injection.json').write_text(json.dumps(result, indent=2) + '\n')
print('MPC_PAGE_INJECTION_VERIFIED', json.dumps(result))
