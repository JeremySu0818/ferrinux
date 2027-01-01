set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
file /home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64
target remote /tmp/opencode/percpu-topology-final2/gdb.sock
set $mutated = 0
set $state = 0x13c8b28
set $early = 0x11bbec0
set $early_flag = 0x121d550
set $apic_template = 0x12b9094
set $acpi_template = 0x12b9090
hbreak *0x108cddd
commands
  silent
  set $delta = *(unsigned long*)($state + 784)
  set $unit_off_cpu1 = *(unsigned long*)($state + 8)
  set $apic_cpu1 = $apic_template + $delta + $unit_off_cpu1
  set $acpi_cpu1 = $acpi_template + $delta + $unit_off_cpu1
  printf "PRE_KICK cpu=%lu early_ptr=%u early_cpu1=%#x published_cpu1_apic=%#x published_cpu1_acpi=%#x\n", $rdx, *(unsigned char*)$early_flag, *(unsigned int*)($early + 256 + 4), *(unsigned int*)$apic_cpu1, *(unsigned int*)$acpi_cpu1
  if $mutated == 0
    maintenance packet Qqemu.PhyMemMode:1
    set {unsigned int}($early + 256 + 4) = 0xffffffff
    set $mutated = 1
    printf "EARLY_MAP_CPU1_CORRUPTED early=%#x published_apic=%#x published_acpi=%#x\n", *(unsigned int*)($early + 256 + 4), *(unsigned int*)$apic_cpu1, *(unsigned int*)$acpi_cpu1
  end
  continue
end
continue
