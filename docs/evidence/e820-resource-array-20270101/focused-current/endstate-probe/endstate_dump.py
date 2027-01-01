import gdb

inf = gdb.selected_inferior()
PCI = 0x11d3bc8
DEV = 0x11d3ca8
TREE = 0x11b61b0
INLINE = 0x11ba430
NIL = 0xffffffff

def u8(addr):
    return int.from_bytes(inf.read_memory(addr, 1).tobytes(), 'little')

def u32(addr):
    return int.from_bytes(inf.read_memory(addr, 4).tobytes(), 'little')

def u64(addr):
    return int.from_bytes(inf.read_memory(addr, 8).tobytes(), 'little')

def rec(rid):
    if rid == NIL or rid >= 256:
        return None
    return INLINE + rid * 64

def link(rid, offset):
    addr = rec(rid)
    return None if addr is None else u64(addr + offset)

wins = [u32(PCI + 0x80 + i * 4) for i in range(6)]
busn = u32(PCI + 0x19e8)
print('WINS', wins, 'BUSN', busn)
for index, rid in enumerate(wins):
    child = link(rid, 56)
    count = 0
    while child is not None and child != NIL:
        addr = rec(child)
        if addr is None:
            print('CHILD_EXTERNAL', index, child)
            break
        print('CHILD', index, 'rid=%#x' % child,
              'range=%#x-%#x' % (u64(addr), u64(addr + 8)),
              'parent=%#x' % u64(addr + 40))
        count += 1
        child = link(child, 48)
    print('CHILD_COUNT', index, count)
addr = rec(busn)
if addr is not None:
    print('BUSN_STATE', 'range=%#x-%#x' % (u64(addr), u64(addr + 8)),
          'flags=%#x' % u64(addr + 24), 'parent=%#x' % u64(addr + 40))
rsp = int(gdb.parse_and_eval('$rsp'))
print('EVENTS', 'current=%#x' % u32(TREE + 0x8280),
      'before=%#x' % u32(rsp + 0x45c))
print('SAVED_COUNTS', 'io=%lu' % u64(rsp + 0x4f8),
      'mem=%lu' % u64(rsp + 0x4f0))
print('ROOTS', 'ioport=%#x' % u32(0x11d3bc0),
      'iomem=%#x' % u32(TREE + 0x8284))
