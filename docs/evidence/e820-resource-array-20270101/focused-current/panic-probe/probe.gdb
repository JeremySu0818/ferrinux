set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/root-window-panic-gdb.sock
hbreak *0x10c0f30
commands
  silent
  printf "PANIC_PCI rip=%#lx rsp=%#lx return=%#lx\n", $rip, $rsp, *(unsigned long*)$rsp
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  x/12i $rip
  bt
  kill
end
continue
