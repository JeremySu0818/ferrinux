set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote 127.0.0.1:1260
break *0x105ce50
commands
  silent
  printf "FIND pc=%#lx rbx=%#lx r14=%#lx r13=%#lx r12=%#lx r15=%#lx\n", $pc, $rbx, $r14, $r13, $r12, $r15
  continue
end
break *0x105cecf
commands
  silent
  printf "RESERVE pc=%#lx found=%#lx size=%#lx limit=%#lx\n", $pc, $rbx, $r14, $r13
  continue
end
break *0x105ced4
commands
  silent
  printf "RESERVED pc=%#lx error=%#x rax=%#lx rbx=%#lx\n", $pc, *(unsigned char*)($rsp+0x153d0), $rax, $rbx
  continue
end
break *0x105cee2
commands
  silent
  printf "ALLOC_RETURN pc=%#lx rax=%#lx rbx=%#lx r14=%#lx r13=%#lx\n", $pc, $rax, $rbx, $r14, $r13
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  kill
end
break *0x1064221
commands
  silent
  printf "RESERVE_ERROR pc=%#lx rax=%#lx rbx=%#lx\n", $pc, $rax, $rbx
  kill
end
continue
