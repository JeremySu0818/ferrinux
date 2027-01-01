set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux
target remote 127.0.0.1:1261
break *0xffffffff8360b900
commands
  silent
  printf "ALLOC_INTERNAL size=%#lx align=%#lx caller=%#lx\n", $rdi, $rsi, *(unsigned long*)$rsp
  bt 4
  continue
end
break *0xffffffff8360ad90
commands
  silent
  printf "RESERVE base=%#lx size=%#lx nid=%lu flags=%#lx caller=%#lx\n", $rdi, $rsi, $rdx, $rcx, *(unsigned long*)$rsp
  continue
end
break *0xffffffff835f6009
commands
  silent
  printf "SNAP REF_NR_PAGES=%#lx\n", $rax
  kill
end
continue
