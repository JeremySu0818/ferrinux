set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote 127.0.0.1:1260
break *0x113b120
commands
  silent
  printf "RESERVE list=%#lx base=%#lx size=%#lx flags=%#lx caller=%#lx\n", $rsi, $rdx, $rcx, $r8, *(unsigned long*)$rsp
  continue
end
break *0x107adee
commands
  silent
  printf "SNAP RUST_NR_PAGES=%#lx\n", $rax
  kill
end
continue
