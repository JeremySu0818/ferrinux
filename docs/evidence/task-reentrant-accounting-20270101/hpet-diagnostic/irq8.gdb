set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote 127.0.0.1:1261
break *0x10ab560
commands
  silent
  printf "CMOS_PROBE phase1=%u fired=%u\n", *(unsigned char*)0x1336526, *(unsigned int*)0x1333a98
  continue
end
break *0x10074b0
commands
  silent
  set $base = *(unsigned long*)0x13306a8
  printf "RTC_IRQ fired_before=%u cfg=%#x cmp=%#x counter=%#x\n", *(unsigned int*)0x1333a98, *(unsigned int*)($base+0x120), *(unsigned int*)($base+0x128), *(unsigned int*)$base
  kill
end
continue
