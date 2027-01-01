# HPET post-reinit diagnostic — 2027-01-01

Job `2d48b8b62498` exited 99 because the diagnostic invoked QEMU directly rather
than through `run_kernel.sh`'s exit-code mapper. The raw log contains the full
boot through `FERRINUX-INIT: done, requesting orderly shutdown`; this is the
expected `isa-debug-exit` result, not a kernel panic or a matrix pass.

The paused diagnostic observed:

```
RTC_RETURN fired=1 cfg=0x130 cmp=0x31aa8a4
[Inferior 1 (process 1) exited with code 0143]
```

`0143` is QEMU's expected debug-exit status 99. The handler-return snapshot has
the fired counter set and T1 enable clear after `hpet_rtc_timer_reinit`, which is
the valid post-reinit state. The job receipt, raw serial log, GDB script, and
this observed output are preserved. The failed matrix in
`../matrix-acceptance-failed/` shows why the separate endstate reads need an
IRQ-consistent snapshot.
