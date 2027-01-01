set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/cpu-number-candidate/gdb.sock
set $state = 0x13c8b28
set $template = 0x12b9090
hbreak *0x10f4580 if $rdi == 1
continue
set $delta = *(unsigned long*)($state + 784)
set $unit_off = *(unsigned long*)($state + 8)
set $pc_addr = $template + $delta + $unit_off
printf "BEFORE_INJECT cpu=%lu cpu_number=%#x raw_addr=%#lx\n", $rdi, *(unsigned int*)$pc_addr, $pc_addr
maintenance packet Qqemu.PhyMemMode:1
set {unsigned int}$pc_addr = 0xff
printf "INJECTED cpu_number=%#x\n", *(unsigned int*)$pc_addr
detach
