import gdb
import json
import os
from pathlib import Path

out = Path(os.environ.get('NO_MPS_OUT', '/tmp/opencode/no-mps-no-madt-reference'))
out.mkdir(parents=True, exist_ok=True)
inf = gdb.selected_inferior()
address = 0xf66c0
original = bytes(inf.read_memory(address, 16))
if original[:4] != b'_MP_':
    raise RuntimeError(f'expected MPF signature at {address:#x}, got {original!r}')
if sum(original) & 0xff:
    raise RuntimeError('original MPF checksum is nonzero')
inf.write_memory(address, bytes(16))
after = bytes(inf.read_memory(address, 16))
if after != bytes(16) or after[:4] == b'_MP_':
    raise RuntimeError('MPF invalidation readback failed')
(out / 'mpf-before.bin').write_bytes(original)
(out / 'mpf-after.bin').write_bytes(after)
result = {
    'injection_verified': True,
    'mpf_base': hex(address),
    'original_mpf': original.hex(),
    'after_mpf': after.hex(),
}
(out / 'injection.json').write_text(json.dumps(result, indent=2) + '\n')
print('NO_MPS_INJECTION_VERIFIED', json.dumps(result))
