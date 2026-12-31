#!/usr/bin/env python3
import struct
import sys
from pathlib import Path

image = Path(sys.argv[1])
data = image.read_bytes()

def u16(off): return struct.unpack_from('<H', data, off)[0]
def u32(off): return struct.unpack_from('<I', data, off)[0]
def u64(off): return struct.unpack_from('<Q', data, off)[0]

shoff = u64(0x28)
shentsize = u16(0x3a)
shnum = u16(0x3c)
shstrndx = u16(0x3e)
sections = []
for i in range(shnum):
    off = shoff + i * shentsize
    sections.append({
        'name_off': u32(off), 'type': u32(off + 4), 'flags': u64(off + 8),
        'addr': u64(off + 16), 'offset': u64(off + 24), 'size': u64(off + 32),
    })
shstr = sections[shstrndx]
for s in sections:
    start = shstr['offset'] + s['name_off']
    end = data.index(0, start)
    s['name'] = data[start:end].decode()

def file_offset(addr):
    for s in sections:
        if s['type'] != 8 and s['addr'] <= addr < s['addr'] + s['size']:
            return s['offset'] + addr - s['addr']
    raise ValueError(f'unmapped virtual address {addr:#x}')

def cstring(addr):
    off = file_offset(addr)
    end = data.index(0, off)
    return data[off:end]

symbols = {}
for line in image.with_name('System.map').read_text().splitlines():
    fields = line.split()
    if len(fields) >= 3:
        symbols[fields[2]] = int(fields[0], 16)

param_start = symbols['__start___param']
param_stop = symbols['__stop___param']
assert (param_stop - param_start) % 40 == 0
params = []
for addr in range(param_start, param_stop, 40):
    name_addr = u64(file_offset(addr))
    params.append(cstring(name_addr).decode('ascii'))

setup_start = symbols['__setup_start']
setup_stop = symbols['__setup_end']
assert (setup_stop - setup_start) % 24 == 0
setups = []
for addr in range(setup_start, setup_stop, 24):
    text_addr = u64(file_offset(addr))
    function_addr = u64(file_offset(addr + 8))
    early = u32(file_offset(addr + 16))
    setups.append((cstring(text_addr).decode('ascii'), function_addr, early))

print(f'params={len(params)} setups={len(setups)} early={sum(x[2] != 0 for x in setups)} non_early={sum(x[2] == 0 for x in setups)} null_funcs={sum(x[1] == 0 for x in setups)}')
for name in ['console', 'panic', 'quiet', 'nokaslr', 'init=', 'rdinit=', 'initcall_blacklist=']:
    print(name, 'param' if name in params else '', 'setup' if any(x[0] == name for x in setups) else '')
print('PARAM_NAMES')
for name in params:
    print(name)
print('SETUP_ENTRIES')
for name, function, early in setups:
    print(f'{early}\t{function:#x}\t{name}')
