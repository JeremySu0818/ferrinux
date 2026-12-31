set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote 127.0.0.1:1260
set $injected = 0
break *0x105ce56 if $injected == 0
commands
  silent
  printf "INJECT_CALL pc=%#lx return_place=%#lx expected=%#lx self=%#lx expected_self=%#lx rsp=%#lx\n", $pc, $rdi, $rsp+0x26380, $rsi, $rsp+0x153d0, $rsp
  if $rdi != $rsp+0x26380 || $rsi != $rsp+0x153d0
    printf "UNEXPECTED_CALL_STATE; no write performed\n"
    kill
  end
  set $injected = 1
  set *(unsigned long*)$rdi = 0
  set *(unsigned long*)($rdi+8) = 0
  set *(unsigned long*)($rdi+16) = 0
  set $pc = 0x105ce5b
  continue
end
break *0x105ce5b
commands
  silent
  printf "AFTER_INJECT option=%#lx rsp=%#lx\n", *(unsigned long*)$rdi, $rsp
  continue
end
continue
