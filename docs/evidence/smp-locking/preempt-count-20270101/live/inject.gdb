set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/preempt-count-candidate/gdb.sock
set $state = 0x13c8b28
set $template = 0x12b9090
hbreak *0x10f69f0
continue
set $delta = *(unsigned long*)($state + 784)
set $unit_off = *(unsigned long*)$state
set $pc_addr = $template + $delta + $unit_off
printf "BEFORE_INJECT pc=%#lx raw=%#lx\n", $pc_addr, *(unsigned long*)$pc_addr
maintenance packet Qqemu.PhyMemMode:1
set {unsigned long}$pc_addr = 0x8000000000000007
printf "INJECTED raw=%#lx\n", *(unsigned long*)$pc_addr
hbreak *0x10f69e0
continue
printf "AFTER_RESTORE pc=%#lx raw=%#lx\n", $pc_addr, *(unsigned long*)$pc_addr
x/i $pc
detach
