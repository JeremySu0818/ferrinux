import gdb

inf = gdb.selected_inferior()

def u8(addr):
    return int.from_bytes(inf.read_memory(addr, 1).tobytes(), 'little')

def u32(addr):
    return int.from_bytes(inf.read_memory(addr, 4).tobytes(), 'little')

def u64(addr):
    return int.from_bytes(inf.read_memory(addr, 8).tobytes(), 'little')

print('DEV_ORDER', [u64(0x11d3bc8 + i * 8) for i in range(6)])
for slot in range(6):
    base = 0x11d3ca8 + slot * 0x190
    did = u32(base + 0x178)
    print('DEV', slot, 'devfn=%#x' % u8(base + 0x184),
          'hdr=%#x' % u8(base + 0x186), 'added=%#x' % u8(base + 0x18d),
          'did=%#x' % did)
    if did != 0xffffffff:
        model = 0x12930b0 + did * 0x2d0
        print('MODEL', did, 'used=%#x' % u8(model + 0x2b8),
              'bus=%#x' % u64(model + 0x78))

wanted = {
    (0xfd000000, 0xfdffffff): 'video-bar0',
    (0xfeb80000, 0xfeb9ffff): 'e1000-bar0',
    (0xfeba0000, 0xfebbffff): 'e1000-bar1',
    (0xfebd0000, 0xfebd3fff): 'e1000-bar3',
    (0xfebd4000, 0xfebd4fff): 'video-bar2',
    (0xfebd5000, 0xfebd5fff): 'ahci-bar5',
    (0xfeb40000, 0xfeb7ffff): 'e1000-rom',
    (0x600, 0x67f): 'ich-quirk0',
    (0x700, 0x73f): 'smbus-bar4',
    (0xc040, 0xc05f): 'e1000-bar2',
    (0xc060, 0xc07f): 'ahci-bar4',
    (0x80000000, 0xafffffff): 'root-mem32',
    (0xc0000000, 0xfebfffff): 'root-mem-low',
    (0x180000000, 0x97fffffff): 'root-mem-high',
}
base = 0x11b61b0
try:
    data = inf.read_memory(base, 0x20000).tobytes()
except Exception as error:
    print('RESOURCE_SCAN_ERROR', error)
else:
    for offset in range(0, len(data) - 64, 8):
        start = int.from_bytes(data[offset:offset + 8], 'little')
        end = int.from_bytes(data[offset + 8:offset + 16], 'little')
        key = (start, end)
        if key not in wanted:
            continue
        addr = base + offset
        flags = int.from_bytes(data[offset + 24:offset + 32], 'little')
        parent = int.from_bytes(data[offset + 40:offset + 48], 'little')
        sibling = int.from_bytes(data[offset + 48:offset + 56], 'little')
        child = int.from_bytes(data[offset + 56:offset + 64], 'little')
        print('RES', wanted[key], 'addr=%#x' % addr, 'flags=%#x' % flags,
              'parent=%#x' % parent, 'sibling=%#x' % sibling, 'child=%#x' % child)
