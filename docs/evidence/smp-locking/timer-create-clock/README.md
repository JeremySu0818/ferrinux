# Timer creation on clocks without a callback

In the pinned Linux `kernel/time/posix-timers.c:466-489`, the presence of a
`timer_create` callback is tested before timer allocation and ID assignment.
The raw and coarse clock tables and `clock_posix_dynamic` omit that callback.
The Rust syscall now returns `EOPNOTSUPP` for those clocks and preserves the
prior `sigevent` copy and clock ID resolution order.

In matched Q35 boots, the previous image returned `ENOSYS` for four applicable
clock IDs. The new image matches all 14 probe fields, including unchanged ID
outputs after rejection, `EINVAL` for an invalid clock ID, `EFAULT` when
copying the event fails, and ID 0 on the first successful CPU timer creation.
The staged workspace passed 2,800 tests, image build and verification passed,
and all 20 Q35 comparisons passed on first attempts. Payload fmt and host
Clippy retain the same formatting and no-std unwinding diagnostics.

`run.tar.gz` contains the probe source and initramfs, the raw boot logs,
build identity and matrix results. The probe's `/init` was built with
`rustc --edition 2021 --target x86_64-unknown-none -C panic=abort -C opt-level=2 -C relocation-model=static -C strip=symbols` and packed with `cpio -o -H newc`.
Common-clock creation and signal-producing modes remain open.
