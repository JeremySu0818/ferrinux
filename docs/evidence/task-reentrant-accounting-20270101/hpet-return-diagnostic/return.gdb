set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote 127.0.0.1:1262
break *0x100757b
commands
  silent
  set $base = *(unsigned long*)0x13306a8
  printf "RTC_RETURN fired=%u cfg=%#x cmp=%#x\n", *(unsigned int*)0x1333a98, *(unsigned int*)($base+0x120), *(unsigned int*)($base+0x128)
  continue
end
break *0x1004260
commands
  silent
  set $base = *(unsigned long*)0x13306a8
  printf "UNWIND fired=%u cfg=%#x cmp=%#x\n", *(unsigned int*)0x1333a98, *(unsigned int*)($base+0x120), *(unsigned int*)($base+0x128)
  bt
  kill
end
continue
