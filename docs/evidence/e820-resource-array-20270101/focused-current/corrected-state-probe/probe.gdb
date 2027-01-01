set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/root-window-corrected-state-gdb.sock
hbreak *0x10c7d1d
commands
  silent
  printf "NDEV_CHECK rip=%#lx ndev=%lu fixups=%lu nprints=%u\n", $rip, *(unsigned long*)0x11d3c90, *(unsigned long*)0x11d3c98, *(unsigned char*)0x11c086c
  continue
end
hbreak *0x10c7d2b
commands
  silent
  printf "FIXUP_CHECK rip=%#lx ndev=%lu fixups=%lu nprints=%u\n", $rip, *(unsigned long*)0x11d3c90, *(unsigned long*)0x11d3c98, *(unsigned char*)0x11c086c
  continue
end
hbreak *0x10c7d51
commands
  silent
  printf "DEVICE_CHECK rip=%#lx slot=%lu offset=%#lx is_added=%u hdr=%u ndev=%lu\n", $rip, $rdi, $rax, *(unsigned char*)($rax+0x11d3e2c), *(unsigned char*)($rax+0x11d3e35), *(unsigned long*)0x11d3c90
  continue
end
hbreak *0x10c0f30
commands
  silent
  printf "PANIC_PCI rip=%#lx return=%#lx ndev=%lu fixups=%lu nprints=%u\n", $rip, *(unsigned long*)$rsp, *(unsigned long*)0x11d3c90, *(unsigned long*)0x11d3c98, *(unsigned char*)0x11c086c
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  x/32gx 0x11d3bc8
  x/32gx 0x11d3ca8
  x/16gx 0x11b61b0
  bt
  kill
end
continue
