set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/root-window-level6-branches-gdb.sock
python
import gdb
class TakenBranch(gdb.Breakpoint):
    def __init__(self, address, mnemonic):
        super().__init__("*" + hex(address), gdb.BP_BREAKPOINT)
        self.address = address
        self.mnemonic = mnemonic
    def stop(self):
        flags = int(gdb.parse_and_eval("$eflags"))
        cf = bool(flags & 1)
        zf = bool(flags & 0x40)
        sf = bool(flags & 0x80)
        of = bool(flags & 0x800)
        m = self.mnemonic
        if m == "jmp": taken = True
        elif m == "je": taken = zf
        elif m == "jne": taken = not zf
        elif m == "jb": taken = cf
        elif m == "jae": taken = not cf
        elif m == "jbe": taken = cf or zf
        elif m == "ja": taken = not cf and not zf
        elif m == "jge": taken = sf == of
        elif m == "jl": taken = sf != of
        elif m == "jle": taken = zf or sf != of
        elif m == "jg": taken = not zf and sf == of
        elif m in ("jo",): taken = of
        elif m in ("jno",): taken = not of
        elif m in ("jp", "jpe"): taken = bool(flags & 4)
        elif m in ("jnp", "jpo"): taken = not bool(flags & 4)
        elif m == "js": taken = sf
        elif m == "jns": taken = not sf
        else: taken = False
        if taken:
            gdb.write("TAKEN %#x %s eflags=%#lx\n" % (self.address, self.mnemonic, flags))
        return False
branches = []
branches.append(TakenBranch(0x1093f45, "je"))
branches.append(TakenBranch(0x1093f65, "je"))
branches.append(TakenBranch(0x1095718, "jne"))
branches.append(TakenBranch(0x1095721, "je"))
branches.append(TakenBranch(0x10957e4, "jae"))
branches.append(TakenBranch(0x10957f5, "jne"))
branches.append(TakenBranch(0x1095813, "jne"))
branches.append(TakenBranch(0x1095833, "jmp"))
branches.append(TakenBranch(0x1095902, "je"))
branches.append(TakenBranch(0x1095916, "je"))
branches.append(TakenBranch(0x1095957, "ja"))
branches.append(TakenBranch(0x1095961, "jmp"))
branches.append(TakenBranch(0x109596a, "je"))
branches.append(TakenBranch(0x1095973, "jne"))
branches.append(TakenBranch(0x109597b, "je"))
branches.append(TakenBranch(0x109598f, "je"))
branches.append(TakenBranch(0x1095b7d, "jmp"))
branches.append(TakenBranch(0x1095bd3, "je"))
branches.append(TakenBranch(0x1095c6b, "jne"))
branches.append(TakenBranch(0x1095c7d, "jne"))
branches.append(TakenBranch(0x1095c8b, "jne"))
branches.append(TakenBranch(0x1095c98, "jne"))
branches.append(TakenBranch(0x1095cb4, "jne"))
branches.append(TakenBranch(0x1095ccc, "jne"))
branches.append(TakenBranch(0x1095cd9, "jne"))
branches.append(TakenBranch(0x1095ce6, "jne"))
branches.append(TakenBranch(0x1095cf7, "jne"))
branches.append(TakenBranch(0x1095d04, "jne"))
branches.append(TakenBranch(0x1095d10, "jne"))
branches.append(TakenBranch(0x1095d1d, "jne"))
branches.append(TakenBranch(0x1095d2a, "jne"))
branches.append(TakenBranch(0x1095d37, "jne"))
branches.append(TakenBranch(0x1095d44, "jne"))
branches.append(TakenBranch(0x1095d50, "jne"))
branches.append(TakenBranch(0x1095d5d, "jne"))
branches.append(TakenBranch(0x1095d6a, "jne"))
branches.append(TakenBranch(0x1095d77, "jne"))
branches.append(TakenBranch(0x1095d84, "jne"))
branches.append(TakenBranch(0x1095d90, "jne"))
branches.append(TakenBranch(0x1095d9d, "jne"))
branches.append(TakenBranch(0x1095daa, "jne"))
branches.append(TakenBranch(0x1095db7, "jne"))
branches.append(TakenBranch(0x1095ddc, "jne"))
branches.append(TakenBranch(0x1095de4, "je"))
branches.append(TakenBranch(0x1095df1, "jne"))
branches.append(TakenBranch(0x1095dfe, "jne"))
branches.append(TakenBranch(0x1095e19, "jne"))
branches.append(TakenBranch(0x1095e29, "jne"))
branches.append(TakenBranch(0x1095f5a, "je"))
branches.append(TakenBranch(0x1095fe1, "jne"))
branches.append(TakenBranch(0x1095ffa, "jmp"))
branches.append(TakenBranch(0x1096005, "je"))
branches.append(TakenBranch(0x1096138, "je"))
branches.append(TakenBranch(0x109616a, "jne"))
branches.append(TakenBranch(0x1096180, "jne"))
branches.append(TakenBranch(0x1096196, "jne"))
branches.append(TakenBranch(0x10961b5, "jne"))
branches.append(TakenBranch(0x10961d2, "jne"))
branches.append(TakenBranch(0x1096200, "jne"))
branches.append(TakenBranch(0x1096209, "jne"))
end
hbreak *0x10cb300
commands
  silent
  printf "LEVEL6_PANIC rip=%#lx return=%#lx eflags=%#lx\n", $rip, *(unsigned long*)$rsp, $eflags
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  bt
  kill
end
continue
