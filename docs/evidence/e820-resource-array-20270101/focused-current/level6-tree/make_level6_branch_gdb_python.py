from pathlib import Path
import re

source = Path('/tmp/opencode/mb5c-disassembly.txt').read_text().splitlines()
entries = []
for line in source:
    match = re.match(r'\s*([0-9a-f]+):', line)
    if not match or '1093f8a' not in line:
        continue
    address = int(match.group(1), 16)
    if address == 0x1093f8a or address >= 0x1098780:
        continue
    instruction = line.split('\t')[-1].split()
    if instruction:
        entries.append((address, instruction[0]))

lines = [
    'set pagination off',
    'set confirm off',
    'set debuginfod enabled off',
    'set architecture i386:x86-64',
    'file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64',
    'target remote /tmp/opencode/root-window-level6-branches-gdb.sock',
    'python',
    'import gdb',
    'class TakenBranch(gdb.Breakpoint):',
    '    def __init__(self, address, mnemonic):',
    '        super().__init__("*" + hex(address), gdb.BP_BREAKPOINT)',
    '        self.address = address',
    '        self.mnemonic = mnemonic',
    '    def stop(self):',
    '        flags = int(gdb.parse_and_eval("$eflags"))',
    '        cf = bool(flags & 1)',
    '        zf = bool(flags & 0x40)',
    '        sf = bool(flags & 0x80)',
    '        of = bool(flags & 0x800)',
    '        m = self.mnemonic',
    '        if m == "jmp": taken = True',
    '        elif m == "je": taken = zf',
    '        elif m == "jne": taken = not zf',
    '        elif m == "jb": taken = cf',
    '        elif m == "jae": taken = not cf',
    '        elif m == "jbe": taken = cf or zf',
    '        elif m == "ja": taken = not cf and not zf',
    '        elif m == "jge": taken = sf == of',
    '        elif m == "jl": taken = sf != of',
    '        elif m == "jle": taken = zf or sf != of',
    '        elif m == "jg": taken = not zf and sf == of',
    '        elif m in ("jo",): taken = of',
    '        elif m in ("jno",): taken = not of',
    '        elif m in ("jp", "jpe"): taken = bool(flags & 4)',
    '        elif m in ("jnp", "jpo"): taken = not bool(flags & 4)',
    '        elif m == "js": taken = sf',
    '        elif m == "jns": taken = not sf',
    '        else: taken = False',
    '        if taken:',
    '            gdb.write("TAKEN %#x %s eflags=%#lx\\n" % (self.address, self.mnemonic, flags))',
    '        return False',
    'branches = []',
]
for address, mnemonic in entries:
    lines.append(f'branches.append(TakenBranch({address:#x}, "{mnemonic}"))')
lines.extend([
    'end',
    'hbreak *0x10cb300',
    'commands',
    '  silent',
    '  printf "LEVEL6_PANIC rip=%#lx return=%#lx eflags=%#lx\\n", $rip, *(unsigned long*)$rsp, $eflags',
    '  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15',
    '  bt',
    '  kill',
    'end',
    'continue',
])
out = Path('/tmp/opencode/level6_branches.gdb')
out.write_text('\n'.join(lines) + '\n')
print('candidates', len(entries), 'script', out)
