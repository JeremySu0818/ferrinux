set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/this-cpu-off-candidate/gdb.sock
set $state = 0x13c8b28
set $off_template = 0x12b9098
set $number_template = 0x12b9090
set $callin = 0x13351e8
hbreak *0x10f4700 if $rdi == 1
continue
set $delta = *(unsigned long*)($state + 784)
set $unit_off1 = *(unsigned long*)($state + 8)
set $unit_off2 = *(unsigned long*)($state + 16)
set $off1_addr = $off_template + $delta + $unit_off1
set $off2_addr = $off_template + $delta + $unit_off2
set $number_addr = $number_template + *(unsigned long*)$off1_addr
printf "BEFORE_INJECT off1_addr=%#lx off2_addr=%#lx off1=%#lx off2=%#lx cpu_number=%#x\n", $off1_addr, $off2_addr, *(unsigned long*)$off1_addr, *(unsigned long*)$off2_addr, *(unsigned int*)$number_addr
maintenance packet Qqemu.PhyMemMode:1
set {unsigned long}$off1_addr = *(unsigned long*)$off2_addr
printf "INJECTED off1=%#lx off2=%#lx\n", *(unsigned long*)$off1_addr, *(unsigned long*)$off2_addr
watch -l *(unsigned int*)$callin
continue
printf "CALLIN_WRITE pc=%p bytes=%#x\n", $pc, *(unsigned int*)$callin
x/4ub $callin
detach
