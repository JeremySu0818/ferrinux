# `init=` and `rdinit=` command-line init selection

Base Ferrinux revision: `9408b3d258edb340d280381674f3844aae668a19`.
Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Implementation

The post-echo boot-option parser now handles the pinned `init_setup` and
`rdinit_setup` operations. It stores selected byte slices in boot-lifetime
state, with static fallback command-line storage so an early caller cannot
leave a selected path borrowing a temporary stack array. `run_init` consumes
that state through the existing initramfs lookup and ELF exec producer.

The path order follows `kernel_init_freeable`:

1. Check and attempt `ramdisk_execute_command` (default `/init` or the
   `rdinit=` value).
2. If that exec fails and `execute_command` is set, attempt the `init=` value;
   failure is the pinned `Requested init ... failed` panic rather than the
   ordinary fallback sequence.
3. Otherwise retain the existing `/sbin/init`, `/etc/init`, `/bin/init`, and
   `/bin/sh` fallback order.

A missing ramdisk path takes the bounded `init_eaccess`/`prepare_namespace`
root-access path. An explicit missing `rdinit=` also emits `check access for
rdinit=... failed: -2, ignoring`. Init argument arrays, full VFS path
resolution, non-regular files, general root mounting, dynamic RegionList
growth, NPROC geometry, and the other recorded SMP gates remain open.

## Counterexample and reference behavior

The initial archive has valid `/init` and `/altinit`. With `init=/altinit`,
both reference and the pre-fix Rust run `/init`: the ramdisk init succeeds
first, so `execute_command` is not reached. With `rdinit=/altinit`, the
reference runs `/altinit`, while the pre-fix Rust still runs `/init`.

The priority archive makes `/init` non-executable and keeps `/altinit`
executable. Reference job `637b88e8f615` runs `/init`, reports
`Failed to execute /init (error -13)`, and then runs `/altinit`. The pre-fix
Rust job `85d6fc28a01f` instead tries `/sbin/init`, `/etc/init`, `/bin/init`,
and `/bin/sh`, then emits the no-working-init panic and times out. Raw logs,
metadata, job receipts, and both archives are under `initial/` and
`priority/`.

The reference failure probes establish the remaining expected observations:
missing `rdinit=/missing` emits `check access for rdinit=/missing failed: -2,
ignoring` followed by the bounded root panic; missing `init=/missing` after
the `/init` exec error emits `Run /missing as init process` and `Kernel panic
- not syncing: Requested init /missing failed (error -2).` Their raw logs are under `failures/`.

## Verification records

- Final build/verify job `275422bb61d9` passes on image `72dae2211d876eff15c2082b8c50fb0261f1e2dd27a845a4d52b7b8361942aaf`; see `build-panic-prefix/` for the record, raw log, staged diff hash, image hash, and verification log.
- Final workspace job `d0eeda5c644a` passes **2,534 tests**, zero failed and zero ignored, with matching staged-input and Git blob digests. See `workspace-panic-prefix.log.gz` and `workspace-panic-prefix-job.json`.
- The four successful init-option comparisons in `success-prefix/` are **DIFF-PASS**: valid `/init` priority, `rdinit=/altinit`, non-executable `/init` followed by `init=/altinit`, and priority `rdinit=/altinit`.
- The final missing-`rdinit=` and missing-`init=` raw logs match the reference warning, root-access, and requested-init panic observations. Their expected panic-runner receipts and normalized comparisons are under `failures-prefix/`; both are DIFF-PASS, with expected runner failures retained separately.
- Final Q35 matrix job `943a0bcf1467` passes **20/20 DIFF-PASS**. All eight boots reached the model on attempt 1, with no retries and no model panic sentinel. Raw comparisons, attempts, metadata, and logs are under `matrix-prefix/`. Superseded pre-lifetime-fix attempts remain under `attempts/` and are not used as final proof.
