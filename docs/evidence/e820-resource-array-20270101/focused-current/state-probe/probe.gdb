set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/root-window-state-gdb.sock
hbreak *0x10c390a
commands
  silent
  printf "AFTER_SCAN rip=%#lx max_al=%#x ndev=%lu fixups=%lu nprints=%u\n", $rip, $al, *(unsigned long*)0x11d3bd0, *(unsigned long*)0x11d3bd8, *(unsigned char*)0x11c07ac
  continue
end
hbreak *0x10c3916
commands
  silent
  printf "AFTER_MAX_CHECK rip=%#lx max_al=%#x ndev=%lu fixups=%lu nprints=%u\n", $rip, $al, *(unsigned long*)0x11d3bd0, *(unsigned long*)0x11d3bd8, *(unsigned char*)0x11c07ac
  continue
end
hbreak *0x10c7c6d
commands
  silent
  printf "DEVICE_COUNT_CHECK rip=%#lx ndev=%lu fixups=%lu nprints=%u\n", $rip, *(unsigned long*)0x11d3bd0, *(unsigned long*)0x11d3bd8, *(unsigned char*)0x11c07ac
  continue
end
hbreak *0x10c0f30
commands
  silent
  printf "PANIC_PCI rip=%#lx rsp=%#lx return=%#lx ndev=%lu fixups=%lu nprints=%u\n", $rip, $rsp, *(unsigned long*)$rsp, *(unsigned long*)0x11d3bd0, *(unsigned long*)0x11d3bd8, *(unsigned char*)0x11c07ac
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  x/32gx 0x11d3b08
  x/32gx 0x11d3be8
  x/16gx 0x11b60f0
  bt
  kill
end
continue
