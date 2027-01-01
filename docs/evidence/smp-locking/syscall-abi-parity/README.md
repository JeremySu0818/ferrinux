# Zero-length user copy, timer sigevent validation, and nanosleep parity

Three live syscall boundary mismatches against pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` were confirmed on Q35 and repaired:

1. `include/linux/uaccess.h:183-205` (`_inline_copy_from_user` /
   `_inline_copy_to_user`) returns `0` when `n == 0` even when `access_ok` is
   false. `dispatch_init_syscall`'s `user_write` closure and
   `InitSyscallSink::user_read` checked `access_ok` first, causing
   `rt_sigpending((void *)-1, 0)` to return `-EFAULT` instead of `0`.
2. `kernel/time/posix-timers.c:399-421,498-514` (`good_sigevent` inside
   `do_timer_create`) validates `sigev_signo` (`1..=64`) and
   `sigev_notify_thread_id` (thread-group membership for `SIGEV_THREAD_ID`)
   after allocating/advancing `next_posix_timer_id` and before copying out the
   ID. Previously `timer_create_impl` returned `-ENOSYS` without advancing the
   ID for invalid `sigev_signo` or invalid `_tid` under notify modes `0/2/4`.
3. `kernel/time/hrtimer.c:2507-2522` (`SYSCALL_DEFINE2(nanosleep)`) routes
   relative sleeps through `timespec64_to_ktime` and `CLOCK_MONOTONIC`
   (`hrtimer_nanosleep`), matching `clock_nanosleep(CLOCK_MONOTONIC, 0, ...)`.
   `InitSyscallSink::nanosleep` now uses the same `timespec64_to_ktime` +
   `ktime_add_safe` + `sleep_until(CLOCK_MONOTONIC, ...)` path.

In matched Q35 boots with the identical `/init` probe, the pre-fix image
diverged on 7 of 24 fields (`SIGPEND_KERN_0`, five `good_sigevent` rejections,
and the subsequent `NONE_ID` timer ID `0` vs `5`). After repair (`image`
`f25414ba6384db24938d2761d2b01978dc3bec48f96d9bb9eff67a98e6971d62`), all 24
fields match pinned Linux identically (empty `comparison.diff`). The staged
workspace passes 2,803/0 (`workspace.log.gz`), and all 20/20 Q35 boot
comparisons pass on attempt 1. Valid signal-producing timer modes and common
clock timers remain open at `-ENOSYS`.
