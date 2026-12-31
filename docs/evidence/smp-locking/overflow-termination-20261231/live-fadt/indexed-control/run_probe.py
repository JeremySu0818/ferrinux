#!/usr/bin/env python3
import subprocess
import time
from pathlib import Path

root = Path('/home/jeremy/ferrinux')
out = Path('/tmp/opencode/indexed-fadt-gdb-probe')
out.mkdir(parents=True, exist_ok=True)
qemu = root / '../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
initrd = root / '../ferrinux-ref/initramfs-test.cpio.gz'
append = 'console=ttyS0 panic=-1 nokaslr ' + ' '.join(f'a{i}' for i in range(40))
script = out / 'candidate.gdb'
script.write_text('''set pagination off
set confirm off
set debuginfod enabled off
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
set architecture i386:x86-64
target remote 127.0.0.1:1234
python
import gdb

def select_indexed_second_fadt():
    inf = gdb.selected_inferior()
    list_addr = 0x138e2a8
    globals_addr = 0x1189b28
    desc_size = 24
    count_at = list_addr + 128 * desc_size
    count = int.from_bytes(bytes(inf.read_memory(count_at, 4)), 'little')
    descriptors = []
    first = None
    for index in range(count):
        desc = bytes(inf.read_memory(list_addr + index * desc_size, desc_size))
        address = int.from_bytes(desc[0:8], 'little')
        length = int.from_bytes(desc[8:12], 'little')
        descriptors.append((address, length))
        if desc[12:16] == b'FACP' and first is None:
            first = (index, desc, address, length)
    if first is None:
        raise RuntimeError('original FACP not found')
    index, desc, address, length = first
    table = bytearray(inf.read_memory(address, length))
    new_address = 0x7ff00000
    while any(not (new_address + length <= a or new_address >= a + n)
              for a, n in descriptors):
        new_address += 0x1000
    if new_address + length >= 0x7ffdf000:
        raise RuntimeError('no test copy window')
    new_table = bytearray(table)
    new_table[0x78:0x80] = (0x501).to_bytes(8, 'little')
    new_table[0x80] = 0x31
    new_table[9] = 0
    new_table[9] = (-sum(new_table)) & 0xff
    inf.write_memory(new_address, bytes(new_table))
    new_desc = bytearray(desc)
    new_desc[0:8] = new_address.to_bytes(8, 'little')
    new_index = count
    inf.write_memory(list_addr + new_index * desc_size, bytes(new_desc))
    inf.write_memory(count_at, (new_index + 1).to_bytes(4, 'little'))
    inf.write_memory(globals_addr, new_index.to_bytes(4, 'little'))
    print('INDEXED_CONTROL', 'original_index', index, 'new_index', new_index,
          'original', hex(address), 'copy', hex(new_address),
          'reset', hex(int.from_bytes(new_table[0x78:0x80], 'little')), hex(new_table[0x80]))
end
break *0x103bdf0
commands
  silent
  python select_indexed_second_fadt()
  continue
end
continue
''')
log_path = out / 'candidate-qemu.log'
qlog = open(log_path, 'wb')
proc = subprocess.Popen([str(qemu), '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
                         '-kernel', str(root / 'dist/ferrinux-mb1-x86_64.bin'), '-initrd', str(initrd),
                         '-append', append, '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
                         '-nographic', '-no-reboot', '-s', '-S'], cwd=root,
                        stdout=qlog, stderr=subprocess.STDOUT)
time.sleep(1)
try:
    gdb = subprocess.run(['gdb', '-q', '-batch', '-x', str(script)], cwd=root,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=40)
    (out / 'candidate-gdb.log').write_bytes(gdb.stdout)
    print('gdb_exit', gdb.returncode, flush=True)
    print(gdb.stdout.decode('utf-8', 'backslashreplace')[-3000:], flush=True)
finally:
    try:
        proc.wait(timeout=8)
    except subprocess.TimeoutExpired:
        proc.kill(); proc.wait()
    qlog.close()
    print('qemu_exit', proc.returncode, flush=True)
