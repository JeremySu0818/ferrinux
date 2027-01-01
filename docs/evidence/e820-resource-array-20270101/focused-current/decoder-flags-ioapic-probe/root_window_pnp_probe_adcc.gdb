set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/root-window-pnp-adcc-gdb.sock
hbreak *0x10cc6c0
commands
  silent
  printf "PANIC_PNP rip=%#lx return=%#lx\n", $rip, *(unsigned long*)$rsp
  python exec(compile(open('/tmp/opencode/pnp_dump_adcc.py').read(), '/tmp/opencode/pnp_dump_adcc.py', 'exec'))
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  bt
  kill
end
continue
