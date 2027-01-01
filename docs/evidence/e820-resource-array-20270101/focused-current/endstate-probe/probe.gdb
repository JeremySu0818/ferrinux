set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/root-window-endstate-gdb.sock
hbreak *0x10c0f30
commands
  silent
  printf "PANIC_PCI rip=%#lx return=%#lx ndev=%lu fixups=%lu nprints=%u\n", $rip, *(unsigned long*)$rsp, *(unsigned long*)0x11d3c90, *(unsigned long*)0x11d3c98, *(unsigned char*)0x11c086c
  python exec(compile(open('/tmp/opencode/endstate_dump.py').read(), '/tmp/opencode/endstate_dump.py', 'exec'))
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  bt
  kill
end
continue
