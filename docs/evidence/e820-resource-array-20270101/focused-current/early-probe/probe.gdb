set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/root-window-early-gdb.sock
hbreak *0x10c2780
commands
  silent
  printf "ENTRY disabled=%u root_ready=%u bus=%lu ndev=%lu nprints=%u\n", *(unsigned char*)0x13c2fdf, *(unsigned char*)0x1330e90, *(unsigned long*)0x1330e00, *(unsigned long*)0x11d3bd0, *(unsigned char*)0x11c07ac
  x/8gx 0x1330df8
  continue
end
hbreak *0x10c2c12
commands
  silent
  printf "WALK_DONE rip=%#lx walked=%lu direct_iomem=%lu direct_io=%lu ndev=%lu nprints=%u\n", $rip, $r12, *(unsigned long*)($rsp+0x4e8), *(unsigned long*)($rsp+0x4f0), *(unsigned long*)0x11d3bd0, *(unsigned char*)0x11c07ac
  continue
end
hbreak *0x10c2c20
commands
  silent
  printf "COUNT_OK rip=%#lx walked=%lu direct_iomem=%lu direct_io=%lu ndev=%lu nprints=%u\n", $rip, $r12, *(unsigned long*)($rsp+0x4e8), *(unsigned long*)($rsp+0x4f0), *(unsigned long*)0x11d3bd0, *(unsigned char*)0x11c07ac
  continue
end
hbreak *0x10c0f30
commands
  silent
  printf "PANIC_PCI rip=%#lx return=%#lx walked_r12=%lu direct_iomem=%lu direct_io=%lu ndev=%lu fixups=%lu nprints=%u\n", $rip, *(unsigned long*)$rsp, $r12, *(unsigned long*)($rsp+0x4f0), *(unsigned long*)($rsp+0x4f8), *(unsigned long*)0x11d3bd0, *(unsigned long*)0x11d3bd8, *(unsigned char*)0x11c07ac
  info registers rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15
  x/8gx 0x1330df8
  bt
  kill
end
continue
