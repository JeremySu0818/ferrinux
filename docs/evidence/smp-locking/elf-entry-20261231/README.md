# x86-64 first user instruction

Reference d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5, defconfig
(CONFIG_X86_64, CONFIG_BINFMT_ELF, FRED disabled). Run run.sh with
bash from the root, a fresh absolute directory, reference and candidate.
The two boots use Q35, qemu64, four CPUs, 2048 MiB and norandmaps.

The entry probe saves RFLAGS before combining all fifteen non-stack
GPRs by OR. No nonzero bit can cancel. The control checks argc, stack
alignment, CS, SS, DS, ES, FS, GS and the saved flags before reporting
the GPR result. The same ELF (6bab2e662e73e629d262d48d116e512cb5aee954fd1186f6da51f0bce0ddd516)
ran on all three kernels. With the before argument on 31fb2111, job
172d1313b96a observed ENTRY=dirty and exit 2. Linux had ENTRY=clean
and exit 42. The updated candidate 0f181314 in ff426dc9cca7 also
had ENTRY=clean and exit 42. All three QEMU processes exited 0.

The old stub pushed the IP and SP and left both argument registers
live. The new stub builds the five-word IRET frame before clearing the
GPRs. RAX gets the kernel_execve success value. The BSP uses a flat
GDT and no kernel GS-relative addressing. It reloads FS and GS from
the zero-base user data descriptor first when the CPU producer records
NULL_SEG. The linked assembly is in the two archives. The probe checks
visible selectors, not hidden base registers. Other CPU variants,
compatibility mode, FRED, general task TLS and context switching are
unverified. No task or dispatch closure follows.

Payload fmt passed and target Clippy matched the 38 existing diagnostics
by code and message. All eight release x86-cpuid tests passed. The
workspace gate c4622ecc6c26 ran 2602 tests without skips or failures.
Q35 job 7d3ebee6ee5f passed 20/20 with no retries and eight exits of 99.
