set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux
target remote /tmp/opencode/preempt-reference-inject/gdb.sock
hbreak *0xffffffff8361d0a0
continue
set $off = *(unsigned long*)0xffffffff82d29c40
set $pc_addr = 0xffffffff83891028 + $off
printf "BEFORE_INJECT pc=%#lx raw=%#lx\n", $pc_addr, *(unsigned long*)$pc_addr
set {unsigned long}$pc_addr = 0x8000000000000007
printf "INJECTED raw=%#lx\n", *(unsigned long*)$pc_addr
hbreak *0xffffffff8361d650
continue
printf "AFTER_RESTORE pc=%#lx raw=%#lx\n", $pc_addr, *(unsigned long*)$pc_addr
x/i $pc
detach
