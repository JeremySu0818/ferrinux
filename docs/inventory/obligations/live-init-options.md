# `init=` and `rdinit=` init-selection follow-up

Pinned `init_setup` and `rdinit_setup` (`init/main.c:586-614`) store pointers
into the allocated static command line and mark the corresponding request.
`kernel_init_freeable` first checks and attempts `ramdisk_execute_command`
(default `/init`), then `execute_command` if set, then the default init and
`/sbin/init`, `/etc/init`, `/bin/init`, and `/bin/sh` fallback order. A missing
ramdisk path takes the `init_eaccess`/`prepare_namespace` path; an existing
but failing ramdisk path reports its exec error before the next attempt. A
failing `execute_command` panics as `Requested init ... failed` and does not
enter the ordinary fallback sequence.

Rust retains the selected byte slices in the allocated static command line and
consumes them through the existing initramfs lookup and ELF exec producer. The
initial valid-`/init` priority control, non-executable `/init` exec fallback to
`init=`, missing-`rdinit` warning and root-access path, and requested-init panic
behavior are verified. Bounded initial argv/envp arrays and actual `argv[0]`
selection are verified on image `d52fbea4…` (see
`docs/evidence/smp-locking/init-stack-argv-envp-20261231/`). Complete initial-
stack auxv/stack randomization, full VFS path resolution, non-regular files,
general root mounting, NPROC geometry, and other recorded SMP gates remain open.
Bounded dynamic RegionList growth is verified separately on image `0e1dc669…`.

The counterexample archive and normalized comparison helper are under
`docs/evidence/smp-locking/init-options-20261231/`.

Final candidate image `72dae221…` passes build/verify job `275422bb61d9`,
workspace job `d0eeda5c644a` (2,534 tests), and Q35 matrix job `943a0bcf1467`
(20/20, no retries). Four successful init-option differentials and both
expected panic differentials pass; expected runner failures are retained
separately. Bounded initial argv/envp arrays are verified on image `d52fbea4…`;
complete initial-stack auxv/stack randomization, full VFS/rootfs behavior, NPROC
geometry, and other recorded SMP gates remain open; bounded dynamic RegionList
growth is verified on image `0e1dc669…`.
