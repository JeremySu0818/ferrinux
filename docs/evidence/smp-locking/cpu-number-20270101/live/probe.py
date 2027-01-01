from pathlib import Path
import subprocess
import time

OUT = Path('/tmp/opencode/cpu-number-candidate')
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
set $template = 0x12b9090
hbreak *0x10f4580 if $rdi == 1
continue
set $delta = *(unsigned long*)($state + 784)
set $unit_off = *(unsigned long*)($state + 8)
set $pc_addr = $template + $delta + $unit_off
printf "BEFORE_INJECT cpu=%lu cpu_number=%#x raw_addr=%#lx\\n", $rdi, *(unsigned int*)$pc_addr, $pc_addr
maintenance packet Qqemu.PhyMemMode:1
set {{unsigned int}}$pc_addr = 0xff
printf "INJECTED cpu_number=%#x\\n", *(unsigned int*)$pc_addr
detach
''')
    result = subprocess.run(['gdb', '-q', '-batch', '-x', str(script)], text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=45)
    (OUT / 'inject-gdb.log').write_text(result.stdout)
    print(result.stdout)
    if result.returncode != 0 and 'Target disconnected' not in result.stdout:
        raise RuntimeError(f'GDB failed: {result.returncode}')
    time.sleep(3)
    text = LOG.read_text(errors='replace') if LOG.exists() else ''
    print('POISON_SEEN', 'f21 ap-poison' in text or 'FERRINUX-PANIC-MODEL' in text)
    for line in text.splitlines():
        if any(token in line for token in ('ap-poison', 'FERRINUX-PANIC', 'FERRINUX-INIT', 'smp: Brought up')):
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
