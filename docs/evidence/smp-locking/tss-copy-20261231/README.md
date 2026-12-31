# x86-64 TSS and I/O bitmap

Pin d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5, defconfig on Q35.
The test-only change on 053070d3 failed for task word count and both
32-bit syscall parameters. See before.log.gz. Run cargo test --locked
with -p task --test io_bitmap and -p kernel-syscall --test syscall_cells,
then -p idt. These and allocation failure/retry passed. The release run
of all three crates passed 100 tests. Payload rustfmt also reformatted
existing sections of main.rs. Target Clippy for x86_64-unknown-none
with --locked --all-targets --message-format json reported the same
46 warning code/message pairs with multiplicities before and after.

nm -S on the payload shows 128 bytes between the two GDT labels and
128 bytes for the destination. The old 256-byte copy exceeded both.
The fixed copy operates on one complete table before LTR. Only the
BSP uses the TSS. The current task guard protects the allocation while
copying. No pointer survives the copy. The typed allocation has the
same alignment and layout on release. Inspect native_tss_update_io_bitmap
in the pinned objdump for the 16-byte header, 0x78/0x2080 offsets and
0x4088 invalid base. The linked TSS starts at 0x138f000. Host tests
observe copy suppression, previous extent cleanup and guard words.
The matrix covers boot only. Sharing, VMX limit invalidation, SMP
migration, lockdown and hardware fault delivery remain separate gates.

Workspace 0af05b21d4bf passed 2594 tests. Matrix acdda10f939b passed
20 checks without retry. Probe aaa656ea6172 matched both nine-line
return sequences and RFLAGS against pinned Linux. Ordinary QEMU exits
were 99. Both set-ID probes timed out after their markers (124, runner
3). The comparator covers the captured values only.
