set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux
target remote 127.0.0.1:1261
break *0xffffffff835f6009
commands
  silent
  set $mb = 0xffffffff836b07e0
  set $memory = $mb + 16
  set $reserved = $mb + 56
  set $mcnt = *(unsigned long*)$memory
  set $rcnt = *(unsigned long*)$reserved
  set $mregions = *(unsigned long*)($memory + 24)
  set $rregions = *(unsigned long*)($reserved + 24)
  printf "REF_NR_PAGES=%#lx MEM_TOTAL=%#lx RSV_TOTAL=%#lx MCNT=%lu RCNT=%lu\n", $rax, *(unsigned long*)($memory + 16), *(unsigned long*)($reserved + 16), $mcnt, $rcnt
  set $i = 0
  while $i < $mcnt
    printf "MEMREG %lu base=%#lx size=%#lx flags=%#x nid=%#x\n", $i, *(unsigned long*)($mregions + $i * 24), *(unsigned long*)($mregions + $i * 24 + 8), *(unsigned int*)($mregions + $i * 24 + 16), *(unsigned int*)($mregions + $i * 24 + 20)
    set $i = $i + 1
  end
  set $i = 0
  while $i < $rcnt
    printf "RSVREG %lu base=%#lx size=%#lx flags=%#x nid=%#x\n", $i, *(unsigned long*)($rregions + $i * 24), *(unsigned long*)($rregions + $i * 24 + 8), *(unsigned int*)($rregions + $i * 24 + 16), *(unsigned int*)($rregions + $i * 24 + 20)
    set $i = $i + 1
  end
  kill
end
continue
