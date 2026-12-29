set pagination off
file /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux
target remote localhost:1237
break acpi_is_processor_usable
commands
silent
printf "usable flags=%#x hyper=%#x online=%#x\n", $rdi, *(unsigned int *)&x86_hyper_type, *(unsigned char *)&acpi_support_online_capable
continue
end
break topology_register_apic
commands
silent
printf "register apic=%#x acpi=%#x present=%#x hyper=%#x\n", $rdi, $rsi, $rdx, *(unsigned int *)&x86_hyper_type
continue
end
break topology_init_possible_cpus
commands
silent
delete
printf "topology-complete hyper=%#x online=%#x\n", *(unsigned int *)&x86_hyper_type, *(unsigned char *)&acpi_support_online_capable
continue
end
continue
