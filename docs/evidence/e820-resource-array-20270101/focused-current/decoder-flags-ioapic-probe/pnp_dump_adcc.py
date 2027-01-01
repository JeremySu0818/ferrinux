import gdb

inf = gdb.selected_inferior()
PCI = 0x11d3e18
TREE = 0x11b6400
IO_ROOT_PTR = 0x11d3e10
PCI_TABLE = 0x11bf770
NIL = 0xffffffff

def u8(addr):
    return int.from_bytes(inf.read_memory(addr, 1).tobytes(), 'little')

def u32(addr):
    return int.from_bytes(inf.read_memory(addr, 4).tobytes(), 'little')

def u64(addr):
    return int.from_bytes(inf.read_memory(addr, 8).tobytes(), 'little')

wins = [u32(PCI + 0x80 + i * 4) for i in range(6)]
expected = [
    (0x0, 0xcf7),
    (0xd00, 0xffff),
    (0xa0000, 0xbffff),
    (0x80000000, 0xafffffff),
    (0xc0000000, 0xfebfffff),
    (0x180000000, 0x97fffffff),
]
try:
    data = inf.read_memory(TREE, 0x20000).tobytes()
except Exception as error:
    raise RuntimeError(error)

def find_record(rid, start, end):
    for offset in range(0, len(data) - 64, 8):
        if int.from_bytes(data[offset:offset + 8], 'little') != start:
            continue
        if int.from_bytes(data[offset + 8:offset + 16], 'little') != end:
            continue
        return TREE + offset
    raise RuntimeError('window record not found for rid %#x' % rid)

inline = None
for rid, (start, end) in zip(wins, expected):
    addr = find_record(rid, start, end)
    if inline is None:
        inline = addr - rid * 64
    print('WINDOW', rid, 'addr=%#x' % addr, 'range=%#x-%#x' % (start, end))
if inline is None:
    raise RuntimeError('no inline base')

def rec(rid):
    if rid == NIL or rid >= 256:
        return None
    return inline + rid * 64

def link(rid, offset):
    addr = rec(rid)
    return None if addr is None else u64(addr + offset)

print('INLINE_BASE', '%#x' % inline)
root = u32(IO_ROOT_PTR)
child = link(root, 56)
root_children = []
for index in range(16):
    if child is None or child == NIL:
        break
    addr = rec(child)
    if addr is None:
        print('ROOT_CHILD_EXTERNAL', index, child)
        break
    root_children.append(child)
    print('ROOT_CHILD', index, 'rid=%#x' % child,
          'range=%#x-%#x' % (u64(addr), u64(addr + 8)),
          'flags=%#x' % u64(addr + 24), 'parent=%#x' % u64(addr + 40))
    child = link(child, 48)
print('ROOT_CHILD_COUNT', len(root_children))
for index, rid in enumerate(root_children):
    child = link(rid, 56)
    count = 0
    while child is not None and child != NIL:
        addr = rec(child)
        if addr is None:
            print('CHILD_EXTERNAL', index, child)
            break
        print('CHILD', index, 'rid=%#x' % child,
              'range=%#x-%#x' % (u64(addr), u64(addr + 8)),
              'flags=%#x' % u64(addr + 24), 'parent=%#x' % u64(addr + 40))
        count += 1
        child = link(child, 48)
    print('CHILD_COUNT', index, count)
MODEL = 0x1293300
used_count = 0
for did in range(128):
    rec = MODEL + did * 0x2d0
    if not u8(rec + 0x2b8):
        continue
    used_count += 1
    name_len = u8(rec + 0x2c8)
    name = inf.read_memory(rec + 0x88, name_len).tobytes() if name_len else b''
    if any(prefix in name for prefix in (b'PNP0A08', b'PNP0B00', b'QEMU0002', b'PNP0103', b'LNXPWRBN')):
        print('MODEL_DEV', did, name, 'companion=%#x' % u8(rec + 0x2c0))
print('MODEL_USED_COUNT', used_count)
print('EVENTS', '%#x' % u32(TREE + 0x8280))
print('NPRINTS', '%#x' % u8(PCI_TABLE + 0x134c))
