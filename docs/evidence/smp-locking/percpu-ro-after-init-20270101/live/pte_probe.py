from pathlib import Path
import subprocess
import time

OUT = Path('/tmp/opencode/percpu-ro-after-init-20270101/probe')
OUT.mkdir(parents=True, exist_ok=True)
QEMU = '/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64'
KERNEL = '/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin'
ELF = '/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64'
INITRD = '/home/jeremy/ferrinux-ref/initramfs-test.cpio.gz'
LOG = OUT / 'serial.log'
MONITOR = OUT / 'monitor.sock'
GDB = OUT / 'gdb.sock'
for p in (LOG, MONITOR, GDB):
    p.unlink(missing_ok=True)

lines = subprocess.check_output(['nm', '-S', '-an', '--defined-only', ELF], text=True).splitlines()
def symbol(fragment):
    matches = []
    for line in lines:
        fields = line.split()
        if fields and fragment in fields[-1]:
            matches.append(fields)
    if len(matches) != 1:
        raise RuntimeError(f'symbol {fragment}: {len(matches)} matches: {matches}')
    return int(matches[0][0], 16)

OFFSETS = symbol('__per_cpu_offset')
RO_START = symbol('ferrinux_rodata_start')
RO_END = symbol('ferrinux_rodata_end')
DATA_START = symbol('ferrinux_data_start')
RELOAD = symbol('reload_cr3')
NEW_PML4 = symbol('NEW_PML4')
LIVE_PD = symbol('LIVE_PD_ADDR')
print('symbols', {k: hex(v) for k, v in {
    'offsets': OFFSETS, 'ro_start': RO_START, 'ro_end': RO_END,
    'data_start': DATA_START, 'reload_cr3': RELOAD,
    'new_pml4': NEW_PML4, 'live_pd': LIVE_PD,
}.items()})

cmd = [
    QEMU, '-machine', 'q35', '-cpu', 'qemu64', '-m', '2048', '-smp', '4',
    '-kernel', KERNEL, '-initrd', INITRD, '-append', 'console=ttyS0 panic=-1 quiet',
    '-device', 'isa-debug-exit,iobase=0x501,iosize=0x04', '-display', 'none',
    '-serial', f'file:{LOG}', '-no-reboot', '-S',
    '-monitor', f'unix:{MONITOR},server=on,wait=off',
    '-gdb', f'unix:{GDB},server=on,wait=off',
]
stderr = (OUT / 'qemu.stderr').open('w')
proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=stderr)
try:
    deadline = time.monotonic() + 10
    while (not MONITOR.exists() or not GDB.exists()) and time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f'QEMU exited early: {proc.returncode}')
        time.sleep(0.01)
    if not MONITOR.exists() or not GDB.exists():
        raise RuntimeError('QEMU sockets did not appear')
    script = OUT / 'probe.gdb'
    script.write_text(f'''set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file {ELF}
target remote {GDB}
hbreak *{RELOAD:#x}
continue
printf "AT_RELOAD pc=%p cr3=%#lx offsets=%#lx\\n", $pc, $cr3, {OFFSETS:#x}
x/8gx {OFFSETS:#x}
finish
printf "AFTER_MARK pc=%p cr3=%#lx offsets=%#lx\\n", $pc, $cr3, {OFFSETS:#x}
x/8gx {OFFSETS:#x}
maintenance packet Qqemu.PhyMemMode:1
set $mask = 0x000ffffffffff000
set $pml4e = *(unsigned long *)({NEW_PML4:#x})
set $pdpt = $pml4e & $mask
set $pdpte = *(unsigned long *)($pdpt)
set $pd = $pdpte & $mask
set $pd_index = (({OFFSETS:#x} >> 21) & 0x1ff)
set $pde = *(unsigned long *)($pd + $pd_index * 8)
set $pt = $pde & $mask
set $pt_index = (({OFFSETS:#x} >> 12) & 0x1ff)
set $pte = *(unsigned long *)($pt + $pt_index * 8)
printf "WALK pml4e=%#lx pdpt=%#lx pdpte=%#lx pd=%#lx pd_index=%#lx pde=%#lx pt=%#lx pt_index=%#lx pte=%#lx\\n", $pml4e, $pdpt, $pdpte, $pd, $pd_index, $pde, $pt, $pt_index, $pte
printf "PTE present=%#lx rw=%#lx nx=%#lx ps=%#lx\\n", $pte & 1, ($pte >> 1) & 1, ($pte >> 63) & 1, ($pte >> 7) & 1
if ($pte & 2) != 0
  printf "OFFSET_PAGE_STILL_WRITABLE\\n"
  detach
  quit 1
end
set $data_page = ({DATA_START + 0x1000:#x}) & 0xfffffffffffff000
set $data_pde = *(unsigned long *)($pd + (($data_page >> 21) & 0x1ff) * 8)
set $data_pt = $data_pde & $mask
set $data_pte = *(unsigned long *)($data_pt + (($data_page >> 12) & 0x1ff) * 8)
printf "DATA_CONTROL page=%#lx pte=%#lx rw=%#lx\\n", $data_page, $data_pte, ($data_pte >> 1) & 1
detach
''')
    with (OUT / 'gdb.log').open('w') as gdb_output:
        result = subprocess.run(['gdb', '-q', '-batch', '-x', str(script)], text=True,
                                stdout=gdb_output, stderr=subprocess.STDOUT, timeout=90)
    output = (OUT / 'gdb.log').read_text()
    print(output)
    if result.returncode != 0 and 'Target disconnected' not in output:
        raise RuntimeError(f'GDB failed: {result.returncode}')
    if 'OFFSET_PAGE_STILL_WRITABLE' in output:
        raise RuntimeError('offset page remained writable')
    if 'PTE present=0x1 rw=0 ' not in output:
        raise RuntimeError('missing read-only PTE observation')
    if 'DATA_CONTROL' not in output or 'rw=0x1' not in output.split('DATA_CONTROL', 1)[1]:
        raise RuntimeError('missing writable data control')
finally:
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
    stderr.close()
