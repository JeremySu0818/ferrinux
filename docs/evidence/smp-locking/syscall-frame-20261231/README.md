# x86-64 syscall entry and PID 1 exit

Pin d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5. Run build.sh with bash,
then run.sh with a fresh absolute output path followed by reference
and candidate. Both syscall variants pass 298, whose low byte is 42.
On 3df4c29b, both mapped probes printed STACK=NO and WIDTH=NO, exit
printed 0000012a, and exit_group returned to UD2. Both timed out.
The new image a24149dec165 and Linux both preserve all four red-zone
words, return PID 1 for the high-half variant, report wait status
00002a00 at emergency level and restart with QEMU status 0. See before
and after archives, jobs 7a83b3f0f4af and 55e993bd140e. Linux additionally
dumps a trace. No full panic, SMP, PTI, FRED or IRET fallback claim.

The linked entry uses TSS offset 20 before switching stacks. Each of
21 frame slots is initialized on a 16 KiB kernel stack. Eight more
bytes align the call and are removed before pops. Only the current BSP
enters userspace. sys_exit synchronizes the last thread in do_exit,
while exit_group selects the group code first. Host tests cover those
state fields and both profiles (101 release tests, 2595 workspace).
Payload Clippy dropped one missing safety doc warning (46 to 45).

All 20 matrix checks passed without retries. Job 256db6368e11 then
failed on truncated reference register output (exit 99, no RET).
The second reference capture also truncated. The third and the new
candidate agree for six registers and RET, checking RSI against each
run's EXP. Both register archives preserve the observations.

The first probe linked text at 0x401000. Both reference boots passed
and both old candidates faulted before the probe. See wide-elf for
the original build script (run beside frame.rs) and job c1f09070fe05.
The default link keeps the code inside the original init mapping.
