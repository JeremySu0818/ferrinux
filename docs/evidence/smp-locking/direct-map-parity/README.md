# Direct-map branch parity

The pin's `kernel/params.c:161-184` and `early_param_on_off` use the parameter
name, ignore its value, and stop at the first bare `--`. The direct-map boot
caller now uses the shared `next_arg` port. In the pinned `phys_pmd_init` and
`phys_pud_init`, an upgraded range reaches the large-leaf branch even if the
requested subrange is unaligned. `pfn_pmd` and `pfn_pud` supply the aligned
physical base. The PTE, PMD and PUD tail clears all test `!after_bootmem`.

The focused regressions failed before repair and the 31 arch-x86-mm tests
pass afterward. `workspace.log.gz` records the pinned and staged identities
and 2,798 passing tests. The image built and verified, and QEMU 11.1.4 passed
all 20 Q35 comparisons with eight first-attempt boots. The compressed run
archive contains commands, build identity, raw QEMU logs, comparison outputs
and the before-repair log. Fmt and Clippy pass for arch-x86-mm. Payload fmt
and host Clippy retain the baseline formatting and no-std unwind diagnostics.

The host fixtures measure unaligned large-leaf frame addresses, table counts,
and untouched post-bootmem entries. The Q35 matrix checks the existing qemu64
boot contract. A live post-bootmem mapper, differential boot with 1 GiB pages,
KASLR and NPROC reservation geometry remain open.
