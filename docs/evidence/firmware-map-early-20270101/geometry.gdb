set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote 127.0.0.1:1260
break *0x107b098
commands
  silent
  set $memory = 0x1328e98
  set $reserved = 0x13306c0
  set $map = 0x1331378
  set $failed = 0x13bd8a8
  set $count = *(unsigned long*)($map+16)
  printf "RUST_NR_PAGES=%#lx MAP_COUNT=%lu MAP_FAILED=%lu KEXEC_NR=%u\n", $rax, $count, *(unsigned long*)$failed, *(unsigned int*)0x13306b8
  set $link = *(unsigned long*)$map
  set $i = 0
  while $i < $count
    set $entry = $link - 24
    printf "MAPENTRY %lu entry=%#lx start=%#lx end=%#lx type=%#lx kref=%u state=%#x\n", $i, $entry, *(unsigned long*)$entry, *(unsigned long*)($entry+8), *(unsigned long*)($entry+16), *(unsigned int*)($entry+96), *(unsigned int*)($entry+100)
    set $link = *(unsigned long*)$link
    set $i = $i + 1
  end
  set $mcnt = *(unsigned long*)($memory+0xc30)
  set $rcnt = *(unsigned long*)($reserved+0xc30)
  printf "MEMORY_REGIONS=%lu RESERVED_REGIONS=%lu\n", $mcnt, $rcnt
  kill
end
continue
