from pathlib import Path
import subprocess
import time

OUT = Path('/tmp/opencode/percpu-ro-after-init-20270101/array')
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

def symbol(fragment):
    lines = subprocess.check_output(['nm', '-S', '-an', '--defined-only', ELF], text=True).splitlines()
    matches = []
    for line in lines:
        fields = line.split()
        if fields and fields[-1].endswith(fragment):
            matches.append(fields)
    if len(matches) != 1:
        raise RuntimeError(f'symbol {fragment}: {len(matches)} matches')
    return int(matches[0][0], 16)

STATE = symbol('MB18F_PERCPU_STATE')
OFFSETS = symbol('__per_cpu_offset')
APIC_TEMPLATE = symbol('MB18F_X86_CPU_TO_APICID')
NUMBER_TEMPLATE = symbol('MB18F_CPU_NUMBER')
CALLIN = symbol('F21_CALLIN')
AP_ENTRY = symbol('f21_ap_entry')
TOPO = symbol('f16d3_cpu_to_apicid')
print('symbols', {k: hex(v) for k, v in {
    'state': STATE, 'offsets': OFFSETS, 'apic_template': APIC_TEMPLATE,
    'number_template': NUMBER_TEMPLATE, 'callin': CALLIN,
    'ap_entry': AP_ENTRY, 'topo': TOPO,
}.items()})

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
set $state = {STATE:#x}
set $offsets = {OFFSETS:#x}
set $apic_template = {APIC_TEMPLATE:#x}
set $number_template = {NUMBER_TEMPLATE:#x}
set $callin = {CALLIN:#x}
hbreak *{AP_ENTRY:#x} if $rdi == 1
continue
set scheduler-locking on
set $ap_cpu = $rdi
set $delta = *(unsigned long*)($state + 784)
set $raw1 = $delta + *(unsigned long*)($state + 8)
set $raw2 = $delta + *(unsigned long*)($state + 16)
set $array1 = *(unsigned long*)($offsets + 8)
set $array2 = *(unsigned long*)($offsets + 16)
printf "BEFORE raw1=%#lx raw2=%#lx array1=%#lx array2=%#lx\\n", $raw1, $raw2, $array1, $array2
if $raw1 != $array1 || $raw2 != $array2
  printf "OFFSET_INIT_MISMATCH\\n"
  detach
  quit 1
end
set $control_topo = ((unsigned int (*)(unsigned long, void*)){TOPO:#x})(1, (void*)$state)
printf "TOPO_CONTROL_RETURN cpu1=%#x raw_topo=%#x\\n", $control_topo, *(unsigned int*)($apic_template + $raw1)
maintenance packet Qqemu.PhyMemMode:1
set {{unsigned long}}($offsets + 8) = $array2
printf "INJECTED array1=%#lx array2=%#lx raw1=%#lx raw2=%#lx\\n", *(unsigned long*)($offsets + 8), *(unsigned long*)($offsets + 16), $raw1, $raw2
hbreak *{AP_ENTRY + 0x7c:#x} if $ap_cpu == 1
continue
printf "CALLIN_WRITE pc=%p bytes=%#x cpu_arg=%#lx c=%#lx raw_number1=%#x published_number1=%#x\\n", $pc, *(unsigned int*)$callin, $rdi, $rbx, *(unsigned int*)($number_template + $raw1), *(unsigned int*)($number_template + $array1)
x/4ub $callin
set $expected_topo = *(unsigned int*)($apic_template + $array2)
set $raw_topo = *(unsigned int*)($apic_template + $raw1)
printf "TOPO_BEFORE array1=%#lx array2=%#lx raw1=%#lx expected_array_topo=%#x raw_topo=%#x\\n", *(unsigned long*)($offsets + 8), $array2, $raw1, $expected_topo, $raw_topo
set $topo_ret = ((unsigned int (*)(unsigned long, void*)){TOPO:#x})(1, (void*)$state)
printf "TOPO_DIRECT_RETURN cpu1=%#x expected_array_topo=%#x raw_topo=%#x\\n", $topo_ret, $expected_topo, $raw_topo
detach
''')
    with (OUT / 'inject-gdb-live.log').open('w') as gdb_output:
        result = subprocess.run(['gdb', '-q', '-batch', '-x', str(script)], text=True,
                                stdout=gdb_output, stderr=subprocess.STDOUT, timeout=60)
    output = (OUT / 'inject-gdb-live.log').read_text()
    (OUT / 'inject-gdb.log').write_text(output)
    print(output)
    if result.returncode != 0 and 'Target disconnected' not in output:
        raise RuntimeError(f'GDB failed: {result.returncode}')
    time.sleep(1)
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
