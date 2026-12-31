set pagination off
set confirm off
set debuginfod enabled off
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
set architecture i386:x86-64
target remote 127.0.0.1:1234
python
import gdb

def patch_candidate_fadt():
    inf = gdb.selected_inferior()
    list_addr = 0x138e2a8
    desc_size = 24
    count = int.from_bytes(bytes(inf.read_memory(list_addr + 128 * desc_size, 4)), 'little')
    print('CANDIDATE_TABLE_COUNT', count)
    for index in range(count):
        desc = bytes(inf.read_memory(list_addr + index * desc_size, desc_size))
        if desc[12:16] != b'FACP':
            continue
        address = int.from_bytes(desc[0:8], 'little')
        length = int.from_bytes(desc[8:12], 'little')
        table = bytearray(inf.read_memory(address, length))
        print('PATCH_CANDIDATE_FADT', hex(address), hex(length), hex(int.from_bytes(table[0x78:0x80], 'little')), hex(table[0x80]))
        table[0x78:0x80] = (0x501).to_bytes(8, 'little')
        table[0x80] = 0x31
        table[9] = 0
        table[9] = (-sum(table)) & 0xff
        inf.write_memory(address, bytes(table))
        print('PATCHED_CANDIDATE_RESET', hex(int.from_bytes(table[0x78:0x80], 'little')), hex(table[0x80]))
        return
    raise RuntimeError('FACP descriptor not found')
end
break *0x103bdf0
commands
  silent
  python patch_candidate_fadt()
  continue
end
continue
