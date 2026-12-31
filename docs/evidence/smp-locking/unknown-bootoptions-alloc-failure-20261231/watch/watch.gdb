set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote 127.0.0.1:1260
watch *(unsigned char*)0x138aad8
commands
  silent
  printf "UNKNOWN_PRINT_WATCH pc=%#lx\n", $pc
  info symbol $pc
  bt
  x/24i $pc-32
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  kill
end
continue
