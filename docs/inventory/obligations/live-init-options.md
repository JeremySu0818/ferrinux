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

Rust currently hardcodes `/init` in `run_init` and has no state for either
request. The post-echo boot-option parser must retain the selected byte slices
without borrowing a temporary fallback buffer, and `run_init` must consume
that state through the existing initramfs lookup and ELF exec producer. The
implementation must preserve the initial valid-`/init` priority control,
non-executable `/init` exec fallback to `init=`, missing-`rdinit` warning and
root-access path, and requested-init panic behavior. Init argument arrays,
full VFS path resolution, non-regular files, general root mounting, dynamic
RegionList growth, NPROC geometry, and other recorded SMP gates remain open.

The counterexample archive and normalized comparison helper are under
`docs/evidence/smp-locking/init-options-20261231/`.

Final candidate image `72dae221…` passes build/verify job `275422bb61d9`,
workspace job `d0eeda5c644a` (2,534 tests), and Q35 matrix job `943a0bcf1467`
(20/20, no retries). Four successful init-option differentials and both
expected panic differentials pass; expected runner failures are retained
separately. Init argument arrays, full VFS/rootfs behavior, dynamic RegionList
growth, NPROC geometry, and other recorded SMP gates remain open.
