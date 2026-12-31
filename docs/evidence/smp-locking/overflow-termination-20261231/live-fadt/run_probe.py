#!/usr/bin/env python3
import subprocess
import time
from pathlib import Path

root = Path('/home/jeremy/ferrinux')
out = Path('/tmp/opencode/live-fadt-gdb-probe')
out.mkdir(parents=True, exist_ok=True)
qemu = root / '../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
initrd = root / '../ferrinux-ref/initramfs-test.cpio.gz'
append = 'console=ttyS0 panic=-1 nokaslr ' + ' '.join(f'a{i}' for i in range(40))
ref_script = out / 'reference.gdb'
ref_script.write_text('''set pagination off
set confirm off
set debuginfod enabled off
file /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux
set architecture i386:x86-64
target remote 127.0.0.1:1234
break *0xffffffff819846b0
commands
  silent
  printf "PATCH_REFERENCE_ACPI_GLOBAL\\n"
  set *(unsigned long long *)0xffffffff83925238 = 0x501
  set *(unsigned char *)0xffffffff83925240 = 0x31
  continue
end
continue
''')
cand_script = out / 'candidate.gdb'
cand_script.write_text('''set pagination off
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
''')

def run(name, kernel, script):
    log_path = out / f'{name}-qemu.log'
    qlog = open(log_path, 'wb')
    proc = subprocess.Popen([str(qemu), '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
                             '-kernel', str(kernel), '-initrd', str(initrd), '-append', append,
                             '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04', '-nographic', '-no-reboot',
                             '-s', '-S'], cwd=root, stdout=qlog, stderr=subprocess.STDOUT)
    time.sleep(1)
    try:
        gdb = subprocess.run(['gdb', '-q', '-batch', '-x', str(script)], cwd=root,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=40)
        (out / f'{name}-gdb.log').write_bytes(gdb.stdout)
        print(name, 'gdb_exit=', gdb.returncode, flush=True)
        print(gdb.stdout.decode('utf-8', 'backslashreplace')[-3000:], flush=True)
    finally:
        try:
            proc.wait(timeout=8)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
        qlog.close()
        print(name, 'qemu_exit=', proc.returncode, flush=True)

run('reference', root / '../ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage', ref_script)
run('candidate', root / 'dist/ferrinux-mb1-x86_64.bin', cand_script)
