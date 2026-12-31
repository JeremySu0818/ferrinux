set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux
target remote 127.0.0.1:1260
set $injected = 0
break *0xffffffff835ccdad if $injected == 0
commands
  silent
  printf "REF_INJECT pc=%#lx len=%#lx align=%#lx start=%#lx end=%#lx nid=%#lx\n", $pc, $rdi, $rsi, $rdx, $rcx, $r8
  if $rdi != 9
    printf "UNEXPECTED_REFERENCE_LENGTH; no write performed\n"
    kill
  end
  set $injected = 1
  set $rax = 0
  set $pc = 0xffffffff835ccdb2
  continue
end
break *0xffffffff835ccdb2
commands
  silent
  printf "REF_AFTER_INJECT alloc=%#lx len=%#lx\n", $rax, $rbx
  continue
end
continue
