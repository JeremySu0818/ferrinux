set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/root-window-level6-tree-gdb.sock
hbreak *0x1096209
commands
  silent
  printf "LEVEL6_TREE sibling=%#x index=%lu rec=%#lx\n", $rbx, $r12, $r14
  python exec(compile(open('/tmp/opencode/pnp_dump_level6.py').read(), '/tmp/opencode/pnp_dump_level6.py', 'exec'))
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  kill
end
continue
