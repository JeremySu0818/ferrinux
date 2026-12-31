set pagination off
set confirm off
set debuginfod enabled off
file /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux
set architecture i386:x86-64
target remote 127.0.0.1:1234
break *0xffffffff819846b0
commands
  silent
  printf "PATCH_REFERENCE_ACPI_GLOBAL\n"
  set *(unsigned long long *)0xffffffff83925238 = 0x501
  set *(unsigned char *)0xffffffff83925240 = 0x31
  continue
end
continue
