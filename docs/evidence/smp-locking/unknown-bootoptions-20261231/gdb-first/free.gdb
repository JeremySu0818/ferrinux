set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote 127.0.0.1:1261
break *0x10644c6
commands
  silent
  printf "BEFORE_FREE base=%#lx size=%lu reserved_cnt=%lu reserved_total=%#lx\n", $rbx, $r14, *(unsigned long*)(0x12fe6b8+0xc30), *(unsigned long*)(0x12fe6b8+0xc38)
  x/s $rbx+1
  x/16bx $rbx
  continue
end
break *0x10644cb
commands
  silent
  printf "AFTER_FREE reserved_cnt=%lu reserved_total=%#lx\n", *(unsigned long*)(0x12fe6b8+0xc30), *(unsigned long*)(0x12fe6b8+0xc38)
  kill
end
continue
