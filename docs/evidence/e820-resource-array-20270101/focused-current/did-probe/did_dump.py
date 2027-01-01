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
          'did=%#x' % did, 'used=%#x' % u8(base))
    if did != 0xffffffff:
        rec = 0x1293368 + did * 0x2d0
        print('MODEL', did, 'used=%#x' % u8(rec), 'bus=%#x' % u64(rec + 0x78))
