# `prlimit64` Task Lookup Before Resource Validation Fix (`prlimit64-order-20270101`)

## Upstream Contract (Pinned Linux `v7.3.9` @ `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`)

- `kernel/sys.c:1732-1795` (`SYSCALL_DEFINE4(prlimit64)`):
  1. If `new_rlim != NULL`, `copy_from_user(&new64, new_rlim, sizeof(new64))` -> `-EFAULT`.
  2. Resolve target task `tsk = pid ? find_task_by_vpid(pid) : current`; if `!tsk`, return `-ESRCH`.
  3. Enforce `check_prlimit_permission(tsk, checkflags)`.
  4. Call `do_prlimit(tsk, resource, ...)` (`kernel/sys.c:1502-1565`), which checks
     `resource >= RLIM_NLIMITS` (`-EINVAL`) and `new_rlim->rlim_cur > new_rlim->rlim_max` (`-EINVAL`).
  5. If `!ret && old_rlim`, `copy_to_user(old_rlim, &old64, sizeof(old64))` -> `-EFAULT`
     (after any limit mutation has already committed).

## Defect Fixed

- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` (`InitSyscallSink::prlimit64`) validated
  `resource >= RLIM_NLIMITS` (`-EINVAL`) and `resource != RLIMIT_NPROC` (`-ENOSYS`)
  BEFORE checking `pid != 0 && pid != current_pid` (`-ESRCH`).
- Added reusable `kernel_syscall::prlimit64_validate_target(pid, current_pid, resource)`
  in `rust/kernel/syscall/src/lib.rs`, routed `InitSyscallSink::prlimit64` through it
  using the live `task.pid` after `read_user_rlimit(new)`, and updated the unit test
  sink in `rust/kernel/syscall/tests/getrlimit.rs`.

## Verification Evidence

- Base HEAD: `dd8c6d50c0592c60cece5d6d0ab8eb89386df327`
- Live differential probe (`PRL=`, same no-SSE `/init` ELF on pinned Linux `v7.3.9`
  `bzImage` vs Ferrinux via `tools/qemu/run_kernel.sh` on pinned QEMU 11.1.4;
  archived in `live-diff.tar.gz`):
  - Reference Linux:
    `PRL=-3,-3,-3,-14,-22,-22,-3,-22,-22,-3,-14,-14,-22,-22 MUT=1`
  - Before (`dd8c6d50`):
    `PRL=-22,-22,-38,-14,-22,-22,-3,-22,-22,-3,-14,-14,-22,-22 MUT=1`
    (Cases 0–2 diverged: `pid=99999/res=999`, `pid=-1/res=999`, `pid=99999/res=7`.)
  - After (candidate image `58f5079a7502030c5aa83872b4d2b49616cfc83795f73f82c8444a20fa42130b`):
    `PRL=-3,-3,-3,-14,-22,-22,-3,-22,-22,-3,-14,-14,-22,-22 MUT=1` (14/14 + `MUT=1` exact match).
- Red unit reproduction (`red.log` in `build-and-unit-logs.tar.gz`):
  `prlimit64_checks_pid_before_resource` failed before the fix (`left: -22, right: -3`).
- Green crate checks (`clippy.log`, `test-debug.log`, `test-release.log` in tarball):
  - `rustfmt --check rust/kernel/syscall/src/lib.rs rust/kernel/syscall/tests/getrlimit.rs rust/arch/x86/kernel/kernel-x86-64/src/main.rs`
  - `cargo clippy --manifest-path rust/Cargo.toml --locked -p kernel-syscall --tests -- -D warnings`
  - `cargo test --manifest-path rust/Cargo.toml --locked -p kernel-syscall`: 23/23 passed (debug & release).
- Build & image verification (`build-8a28f521becf.json.gz`,
  `dist/build-record-prlimit64-order-20270101.json`, `build.log` in tarball):
  - Candidate image SHA-256: `58f5079a7502030c5aa83872b4d2b49616cfc83795f73f82c8444a20fa42130b`
- Workspace exercise (`workspace-7a176d8d5f99.json.gz`, `workspace.log.gz`,
  `exercise.log` in tarball): 2,616 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-da407496b0ae.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

- Non-NPROC resource producers, multi-task PID tables (`check_prlimit_permission`
  for foreign tasks), LSM `security_task_prlimit`/`security_task_setrlimit`, and
  cross-image NPROC reservation geometry remain open.
