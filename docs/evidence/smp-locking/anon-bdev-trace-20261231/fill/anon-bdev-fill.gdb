file /home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/vmlinux
set pagination off
set confirm off
set debuginfod enabled off
set architecture i386:x86-64
target remote 127.0.0.1:1234
break start_kernel
break ramfs_fill_super
break nullfs_fs_fill_super
break proc_fill_super
break shmem_fill_super
commands 1
 silent
 printf "\nSTART_KERNEL\n"
 continue
end
commands 2
 silent
 printf "\nRAMFS dev=%d sb=%#lx\n", *(int*)($rdi+0x10), $rdi
 set $type=*(void**)($rdi+0x50)
 if $type != 0
   set $name=*(char**)$type
   x/s $name
 end
 bt 8
 continue
end
commands 3
 silent
 printf "\nNULLFS dev=%d sb=%#lx\n", *(int*)($rdi+0x10), $rdi
 set $type=*(void**)($rdi+0x50)
 if $type != 0
   set $name=*(char**)$type
   x/s $name
 end
 bt 8
 continue
end
commands 4
 silent
 printf "\nPROC dev=%d sb=%#lx\n", *(int*)($rdi+0x10), $rdi
 set $type=*(void**)($rdi+0x50)
 if $type != 0
   set $name=*(char**)$type
   x/s $name
 end
 bt 8
 continue
end
commands 5
 silent
 printf "\nSHMEM dev=%d sb=%#lx\n", *(int*)($rdi+0x10), $rdi
 set $type=*(void**)($rdi+0x50)
 if $type != 0
   set $name=*(char**)$type
   x/s $name
 end
 bt 8
 continue
end
continue
