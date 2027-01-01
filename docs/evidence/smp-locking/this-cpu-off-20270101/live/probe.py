from pathlib import Path
import subprocess
import time

OUT = Path('/tmp/opencode/this-cpu-off-candidate')
OUT.mkdir(parents=True, exist_ok=True)
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
ELF = '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = '/home/jeremy/ferrinux-ref/initramfs-test.cpio.gz'
LOG = OUT / 'inject-serial.log'
MONITOR = OUT / 'monitor.sock'
GDB = OUT / 'gdb.sock'
for p in (LOG, MONITOR, GDB):
    p.unlink(missing_ok=True)
cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
    '-kernel', KERNEL, '-initrd', INITRD, '-append', 'console=ttyS0 panic=-1',
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04', '-display', 'none',
    '-serial', f'file:{LOG}', '-no-reboot', '-S',
    '-monitor', f'unix:{MONITOR},server=on,wait=off',
    '-gdb', f'unix:{GDB},server=on,wait=off',
]
stderr = (OUT / 'inject-qemu.stderr').open('w')
proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=stderr)
try:
    deadline = time.monotonic() + 10
    while (not MONITOR.exists() or not GDB.exists()) and time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f'QEMU exited early: {proc.returncode}')
        time.sleep(0.01)
    if not MONITOR.exists() or not GDB.exists():
        raise RuntimeError('QEMU sockets did not appear')
    script = OUT / 'inject.gdb'
    script.write_text(f'''set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file {ELF}
target remote {GDB}
set $state = 0x13c8b28
set $off_template = 0x12b9098
set $number_template = 0x12b9090
set $callin = 0x13351e8
hbreak *0x10f4700 if $rdi == 1
continue
set $delta = *(unsigned long*)($state + 784)
set $unit_off1 = *(unsigned long*)($state + 8)
set $unit_off2 = *(unsigned long*)($state + 16)
set $off1_addr = $off_template + $delta + $unit_off1
set $off2_addr = $off_template + $delta + $unit_off2
set $number_addr = $number_template + *(unsigned long*)$off1_addr
printf "BEFORE_INJECT off1_addr=%#lx off2_addr=%#lx off1=%#lx off2=%#lx cpu_number=%#x\\n", $off1_addr, $off2_addr, *(unsigned long*)$off1_addr, *(unsigned long*)$off2_addr, *(unsigned int*)$number_addr
maintenance packet Qqemu.PhyMemMode:1
set {{unsigned long}}$off1_addr = *(unsigned long*)$off2_addr
printf "INJECTED off1=%#lx off2=%#lx\\n", *(unsigned long*)$off1_addr, *(unsigned long*)$off2_addr
watch -l *(unsigned int*)$callin
continue
printf "CALLIN_WRITE pc=%p bytes=%#x\\n", $pc, *(unsigned int*)$callin
x/4ub $callin
detach
''')
    result = subprocess.run(['gdb', '-q', '-batch', '-x', str(script)], text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=45)
    (OUT / 'inject-gdb.log').write_text(result.stdout)
    print(result.stdout)
    if result.returncode != 0 and 'Target disconnected' not in result.stdout:
        raise RuntimeError(f'GDB failed: {result.returncode}')
    time.sleep(2)
    text = LOG.read_text(errors='replace') if LOG.exists() else ''
    for line in text.splitlines():
        if any(token in line for token in ('FERRINUX-PANIC', 'FERRINUX-INIT', 'smp: Brought up', 'ap-poison')):
            print('SERIAL', line)
finally:
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    stderr.close()
