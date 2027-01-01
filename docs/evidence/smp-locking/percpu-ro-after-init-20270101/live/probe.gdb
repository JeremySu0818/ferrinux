set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/percpu-ro-after-init-20270101/probe/gdb.sock
hbreak *0x1000353
continue
printf "AT_RELOAD pc=%p cr3=%#lx offsets=%#lx\n", $pc, $cr3, 0x11ac4f8
x/8gx 0x11ac4f8
finish
printf "AFTER_MARK pc=%p cr3=%#lx offsets=%#lx\n", $pc, $cr3, 0x11ac4f8
x/8gx 0x11ac4f8
maintenance packet Qqemu.PhyMemMode:1
set $mask = 0x000ffffffffff000
set $pml4e = *(unsigned long *)(0x13d7000)
set $pdpt = $pml4e & $mask
set $pdpte = *(unsigned long *)($pdpt)
set $pd = $pdpte & $mask
set $pd_index = ((0x11ac4f8 >> 21) & 0x1ff)
set $pde = *(unsigned long *)($pd + $pd_index * 8)
set $pt = $pde & $mask
set $pt_index = ((0x11ac4f8 >> 12) & 0x1ff)
set $pte = *(unsigned long *)($pt + $pt_index * 8)
printf "WALK pml4e=%#lx pdpt=%#lx pdpte=%#lx pd=%#lx pd_index=%#lx pde=%#lx pt=%#lx pt_index=%#lx pte=%#lx\n", $pml4e, $pdpt, $pdpte, $pd, $pd_index, $pde, $pt, $pt_index, $pte
printf "PTE present=%#lx rw=%#lx nx=%#lx ps=%#lx\n", $pte & 1, ($pte >> 1) & 1, ($pte >> 63) & 1, ($pte >> 7) & 1
if ($pte & 2) != 0
  printf "OFFSET_PAGE_STILL_WRITABLE\n"
  detach
  quit 1
end
set $data_page = (0x11ad700) & 0xfffffffffffff000
set $data_pde = *(unsigned long *)($pd + (($data_page >> 21) & 0x1ff) * 8)
set $data_pt = $data_pde & $mask
set $data_pte = *(unsigned long *)($data_pt + (($data_page >> 12) & 0x1ff) * 8)
printf "DATA_CONTROL page=%#lx pte=%#lx rw=%#lx\n", $data_page, $data_pte, ($data_pte >> 1) & 1
detach
