set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote 127.0.0.1:1260
break *0x107adee
commands
  silent
  set $memory = 0x1327e98
  set $reserved = 0x132f6b8
  set $mregions = *(unsigned long*)($memory+0xc00)
  if $mregions == 0
    set $mregions = $memory
  end
  set $rregions = *(unsigned long*)($reserved+0xc00)
  if $rregions == 0
    set $rregions = $reserved
  end
  set $mcnt = *(unsigned long*)($memory+0xc30)
  set $rcnt = *(unsigned long*)($reserved+0xc30)
  printf "RUST_NR_PAGES=%#lx MEM_TOTAL=%#lx RSV_TOTAL=%#lx MCNT=%lu RCNT=%lu\n", $rax, *(unsigned long*)($memory+0xc38), *(unsigned long*)($reserved+0xc38), $mcnt, $rcnt
  set $i = 0
  while $i < $mcnt
    printf "MEMREG %lu base=%#lx size=%#lx flags=%#x nid=%#x\n", $i, *(unsigned long*)($mregions+$i*24), *(unsigned long*)($mregions+$i*24+8), *(unsigned int*)($mregions+$i*24+16), *(unsigned int*)($mregions+$i*24+20)
    set $i = $i + 1
  end
  set $i = 0
  while $i < $rcnt
    printf "RSVREG %lu base=%#lx size=%#lx flags=%#x nid=%#x\n", $i, *(unsigned long*)($rregions+$i*24), *(unsigned long*)($rregions+$i*24+8), *(unsigned int*)($rregions+$i*24+16), *(unsigned int*)($rregions+$i*24+20)
    set $i = $i + 1
  end
  kill
end
continue
