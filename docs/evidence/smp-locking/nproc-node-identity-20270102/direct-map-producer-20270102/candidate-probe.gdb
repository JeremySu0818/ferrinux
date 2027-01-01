set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
target remote 127.0.0.1:1241
watch *(unsigned char*)0x13ccdd9
condition 1 *(unsigned char*)0x13ccdd9 == 1
commands 1
  silent
  set $base = 0xffff888000000000
  set $mask = 0x000ffffffffff000
  set $pages = *(unsigned long*)0x13ccdc8
  set $memory = 0x1336e98
  set $reserved = 0x133fb38
  set $mcnt = *(unsigned long*)($memory + 0xc30)
  set $rcnt = *(unsigned long*)($reserved + 0xc30)
  set $mregions = $memory
  set $rregions = $reserved
  set $root = $cr3 & $mask
  set $root_va = $base + $root
  set $pgd = *(unsigned long long *)($root_va + 273*8)
  set $pud_phys = $pgd & $mask
  set $pud_va = $base + $pud_phys
  set $pmd_phys = *(unsigned long long *)$pud_va & $mask
  set $pmd_va = $base + $pmd_phys
  printf "RUST_CR3=%#lx ROOT_VA=%#lx PGD=%#lx PUD=%#lx PMD=%#lx\n", $cr3, $root_va, $pgd, $pud_phys, $pmd_phys
  x/4gx $root_va+273*8
  x/4gx $pud_va
  x/8gx $pmd_va
  x/4gx 0x1000000
  x/4gx 0xffff888001000000
  set $mtotal = 0
  set $rtotal = 0
  set $i = 0
  while $i < $mcnt
    set $mtotal = $mtotal + *(unsigned long*)($mregions + $i * 24 + 8)
    set $i = $i + 1
  end
  set $i = 0
  while $i < $rcnt
    set $rtotal = $rtotal + *(unsigned long*)($rregions + $i * 24 + 8)
    printf "RUST_RSV %lu base=%#lx size=%#lx flags=%#x nid=%#x\n", $i, *(unsigned long*)($rregions + $i * 24), *(unsigned long*)($rregions + $i * 24 + 8), *(unsigned int*)($rregions + $i * 24 + 16), *(unsigned int*)($rregions + $i * 24 + 20)
    set $i = $i + 1
  end
  printf "RUST_NR_PAGES=%#lx MEM_TOTAL=%#lx RSV_TOTAL=%#lx MCNT=%lu RCNT=%lu\n", $pages, $mtotal, $rtotal, $mcnt, $rcnt
  kill
end
continue
