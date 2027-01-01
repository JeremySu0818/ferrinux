from pathlib import Path
import os
import subprocess
import time

OUT = Path('/tmp/opencode/percpu-topology-baseline')
OUT.mkdir(parents=True, exist_ok=True)
for name in ('gdb-baseline.log', 'qemu-baseline.log', 'qemu-baseline.stderr'):
    (OUT / name).unlink(missing_ok=True)
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
ELF = '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = '/home/jeremy/ferrinux-ref/initramfs-test.cpio.gz'
LOG = OUT / 'qemu-baseline.log'
MONITOR = OUT / 'monitor.sock'
GDB = OUT / 'gdb.sock'
for sock in (MONITOR, GDB):
    sock.unlink(missing_ok=True)
cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
    '-kernel', KERNEL, '-initrd', INITRD, '-append', 'console=ttyS0 panic=-1',
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04',
    '-display', 'none', '-serial', f'file:{LOG}', '-no-reboot', '-S',
    '-monitor', f'unix:{MONITOR},server=on,wait=off',
    '-gdb', f'unix:{GDB},server=on,wait=off',
]
stderr = (OUT / 'qemu-baseline.stderr').open('w')
proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=stderr)
try:
    deadline = time.monotonic() + 10
    while (not MONITOR.exists() or not GDB.exists()) and time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f'QEMU exited early: {proc.returncode}')
        time.sleep(0.01)
    if not MONITOR.exists() or not GDB.exists():
        raise RuntimeError('QEMU sockets did not appear')
    script = OUT / 'baseline.gdb'
    script.write_text(f'''set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file {ELF}
target remote {GDB}
set $mutated = 0
hbreak *0x10f3cd0
commands
  silent
  printf "AP_EARLY apicid=%#lx\\n", $rdi
  if $rdi == 1 && $mutated == 0
    maintenance packet Qqemu.PhyMemMode:1
    set {{unsigned int}}(0x11bbad0 + 256 + 4) = 0xffffffff
    set $mutated = 1
    printf "EARLY_MAP_CPU1_CORRUPTED value=%#x\\n", *(unsigned int*)(0x11bbad0 + 256 + 4)
  end
  continue
end
continue
''')
    result = subprocess.run(['gdb', '-q', '-batch', '-x', str(script)], text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=75)
    (OUT / 'gdb-baseline.log').write_text(result.stdout)
    print(result.stdout)
    if result.returncode != 0:
        raise RuntimeError(f'GDB failed: {result.returncode}')
    try:
        rc = proc.wait(timeout=15)
    except subprocess.TimeoutExpired:
        proc.terminate()
        rc = proc.wait(timeout=5)
    print('QEMU_EXIT', rc)
    text = LOG.read_text(errors='replace') if LOG.exists() else ''
    print('COMPLETION', 'FERRINUX-INIT: done, requesting orderly shutdown' in text)
    print('PANIC', 'FERRINUX-PANIC-MODEL' in text or 'bad-apicid' in text)
    for line in text.splitlines():
        if any(token in line for token in ('FERRINUX-PANIC', 'bad-apicid', 'FERRINUX-INIT', 'smp: Brought up')):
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
