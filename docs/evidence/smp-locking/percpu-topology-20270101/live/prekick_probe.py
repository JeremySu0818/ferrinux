from pathlib import Path
import subprocess
import time

OUT = Path('/tmp/opencode/percpu-topology-final2')
OUT.mkdir(parents=True, exist_ok=True)
for name in ('gdb-prekick.log', 'qemu-prekick.log', 'qemu-prekick.stderr'):
    (OUT / name).unlink(missing_ok=True)
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
ELF = '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = '/home/jeremy/ferrinux-ref/initramfs-test.cpio.gz'
LOG = OUT / 'qemu-prekick.log'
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
stderr = (OUT / 'qemu-prekick.stderr').open('w')
proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=stderr)
try:
    deadline = time.monotonic() + 10
    while (not MONITOR.exists() or not GDB.exists()) and time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f'QEMU exited early: {proc.returncode}')
        time.sleep(0.01)
    if not MONITOR.exists() or not GDB.exists():
        raise RuntimeError('QEMU sockets did not appear')
    script = OUT / 'prekick.gdb'
    script.write_text(f'''set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file {ELF}
target remote {GDB}
set $mutated = 0
set $state = 0x13c8b28
set $early = 0x11bbec0
set $early_flag = 0x121d550
set $apic_template = 0x12b9094
set $acpi_template = 0x12b9090
hbreak *0x108cddd
commands
  silent
  set $delta = *(unsigned long*)($state + 784)
  set $unit_off_cpu1 = *(unsigned long*)($state + 8)
  set $apic_cpu1 = $apic_template + $delta + $unit_off_cpu1
  set $acpi_cpu1 = $acpi_template + $delta + $unit_off_cpu1
  printf "PRE_KICK cpu=%lu early_ptr=%u early_cpu1=%#x published_cpu1_apic=%#x published_cpu1_acpi=%#x\\n", $rdx, *(unsigned char*)$early_flag, *(unsigned int*)($early + 256 + 4), *(unsigned int*)$apic_cpu1, *(unsigned int*)$acpi_cpu1
  if $mutated == 0
    maintenance packet Qqemu.PhyMemMode:1
    set {{unsigned int}}($early + 256 + 4) = 0xffffffff
    set $mutated = 1
    printf "EARLY_MAP_CPU1_CORRUPTED early=%#x published_apic=%#x published_acpi=%#x\\n", *(unsigned int*)($early + 256 + 4), *(unsigned int*)$apic_cpu1, *(unsigned int*)$acpi_cpu1
  end
  continue
end
continue
''')
    result = subprocess.run(['gdb', '-q', '-batch', '-x', str(script)], text=True,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=75)
    (OUT / 'gdb-prekick.log').write_text(result.stdout)
    print(result.stdout)
    gdb_disconnect = 'Target disconnected' in result.stdout
    if result.returncode != 0 and not gdb_disconnect:
        raise RuntimeError(f'GDB failed: {result.returncode}')
    try:
        rc = proc.wait(timeout=15)
    except subprocess.TimeoutExpired:
        proc.terminate()
        rc = proc.wait(timeout=5)
    print('QEMU_EXIT', rc)
    text = LOG.read_text(errors='replace') if LOG.exists() else ''
    completion = 'FERRINUX-INIT: done, requesting orderly shutdown' in text
    panic = 'FERRINUX-PANIC-MODEL' in text or 'bad-apicid' in text or 'ap-poison' in text
    print('COMPLETION', completion)
    print('PANIC', panic)
    print('MUTATION_OBSERVED', 'EARLY_MAP_CPU1_CORRUPTED' in result.stdout)
    print('GDB_DISCONNECT_TOLERATED', gdb_disconnect)
    for line in text.splitlines():
        if any(token in line for token in ('FERRINUX-PANIC', 'bad-apicid', 'ap-poison', 'FERRINUX-INIT', 'smp: Brought up')):
            print('SERIAL', line)
    if not completion or panic or 'EARLY_MAP_CPU1_CORRUPTED' not in result.stdout:
        raise RuntimeError('candidate did not complete the pre-kick discriminating probe')
finally:
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    stderr.close()
