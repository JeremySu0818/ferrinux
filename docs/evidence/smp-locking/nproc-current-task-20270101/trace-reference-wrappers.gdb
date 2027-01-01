set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux
target remote 127.0.0.1:1261
break *0xffffffff8360bed0
commands
  silent
  printf "PANIC_ALLOC size=%#lx caller=%#lx\n", $rdi, *(unsigned long*)$rsp
  continue
end
break *0xffffffff8360ccb0
commands
  silent
  printf "RAW_ALLOC size=%#lx caller=%#lx\n", $rdi, *(unsigned long*)$rsp
  continue
end
break *0xffffffff8360be20
commands
  silent
  printf "TRY_ALLOC size=%#lx caller=%#lx\n", $rdi, *(unsigned long*)$rsp
  continue
end
break *0xffffffff8360bc10
commands
  silent
  printf "EXACT_ALLOC size=%#lx caller=%#lx\n", $rdi, *(unsigned long*)$rsp
  continue
end
break *0xffffffff835f6009
commands
  silent
  printf "SNAP REF_NR_PAGES=%#lx\n", $rax
  kill
end
continue
