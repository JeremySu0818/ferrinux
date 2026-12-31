# Initial exec-stack auxv counterexample

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Branch and owner

Pinned `kernel_execve` copies the filename, then envp and argv strings. Pinned
`create_elf_tables` calls `arch_align_stack`, copies platform/base-platform and
16 random bytes, and emits the architecture and ELF auxv entries in order.
The Rust owner is `build_initial_stack`/`build_initial_stack_with_aux` in
`rust/fs/binfmt-elf/src/lib.rs`, called by `exec_init_file`.

The current Rust builder emits only PHDR/PHENT/PHNUM/PAGESZ/ENTRY and four
zero IDs, omits the filename and platform strings, and has no metadata path
for the other producers. It also lacks the post-argv `arch_align_stack` step.

## Distinguishing input and predictions

The clean probe uses `console=ttyS0 panic=-1 norandmaps`, one `/init` argument,
and the default environment. With randomization disabled, the reference
predicts `AT_MINSIGSTKSZ`, `AT_HWCAP`, `AT_CLKTCK`, `AT_BASE`, `AT_FLAGS`,
`AT_SECURE`, `AT_RANDOM`, `AT_HWCAP2`, `AT_EXECFN`, `AT_PLATFORM`, and the
rseq entries in addition to the old subset. It predicts `EXECFN=/init` and
`PLATFORM=x86_64`, with random and platform strings below the aligned post-argv
pointer. The current candidate predicts only its old nine entries and no
filename/platform strings.

The preserved `before/` logs confirm that distinction. The reference also
shows the alignment relation `platform_end == arch_aligned_post_argv`; the
candidate has no corresponding strings. The bounded implementation will add
only entries with real producers. VDSO, secure-exec, CRNG bytes, and a real
stack-randomization offset remain `None`/open rather than being synthesized.

## Evidence boundary

This milestone does not claim complete auxv or stack-randomization parity.
The probe is test-only userspace code; production values must come from the
existing task, CPU, signal-frame, filename, and architecture producers.
