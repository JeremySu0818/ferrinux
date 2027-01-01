set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/percpu-ro-after-init-20270101/array/gdb.sock
set $state = 0x13c8b28
set $offsets = 0x11ac4f8
set $apic_template = 0x12b90a4
set $number_template = 0x12b9090
set $callin = 0x13351e8
hbreak *0x10f4550 if $rdi == 1
continue
set scheduler-locking on
set $ap_cpu = $rdi
set $delta = *(unsigned long*)($state + 784)
set $raw1 = $delta + *(unsigned long*)($state + 8)
set $raw2 = $delta + *(unsigned long*)($state + 16)
set $array1 = *(unsigned long*)($offsets + 8)
set $array2 = *(unsigned long*)($offsets + 16)
printf "BEFORE raw1=%#lx raw2=%#lx array1=%#lx array2=%#lx\n", $raw1, $raw2, $array1, $array2
if $raw1 != $array1 || $raw2 != $array2
  printf "OFFSET_INIT_MISMATCH\n"
  detach
  quit 1
end
set $control_topo = ((unsigned int (*)(unsigned long, void*))0x103b000)(1, (void*)$state)
printf "TOPO_CONTROL_RETURN cpu1=%#x raw_topo=%#x\n", $control_topo, *(unsigned int*)($apic_template + $raw1)
maintenance packet Qqemu.PhyMemMode:1
set {unsigned long}($offsets + 8) = $array2
printf "INJECTED array1=%#lx array2=%#lx raw1=%#lx raw2=%#lx\n", *(unsigned long*)($offsets + 8), *(unsigned long*)($offsets + 16), $raw1, $raw2
hbreak *0x10f45cc if $ap_cpu == 1
continue
printf "CALLIN_WRITE pc=%p bytes=%#x cpu_arg=%#lx c=%#lx raw_number1=%#x published_number1=%#x\n", $pc, *(unsigned int*)$callin, $rdi, $rbx, *(unsigned int*)($number_template + $raw1), *(unsigned int*)($number_template + $array1)
x/4ub $callin
set $expected_topo = *(unsigned int*)($apic_template + $array2)
set $raw_topo = *(unsigned int*)($apic_template + $raw1)
printf "TOPO_BEFORE array1=%#lx array2=%#lx raw1=%#lx expected_array_topo=%#x raw_topo=%#x\n", *(unsigned long*)($offsets + 8), $array2, $raw1, $expected_topo, $raw_topo
set $topo_ret = ((unsigned int (*)(unsigned long, void*))0x103b000)(1, (void*)$state)
printf "TOPO_DIRECT_RETURN cpu1=%#x expected_array_topo=%#x raw_topo=%#x\n", $topo_ret, $expected_topo, $raw_topo
detach
