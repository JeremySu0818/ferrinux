# HPET IRQ8 diagnostic receipt — 2027-01-01

Job `eccd87080738` exited 0 because the GDB script intentionally killed the
paused VM at the `f14a_irq_rtc0` breakpoint. This is a diagnostic termination,
not a successful kernel boot or payload acceptance.

The raw `job.log` ends with `QEMU: Terminated via GDBstub` and has no init
completion sentinel. The image in the job command is
`ef68a6180ec3ca9a0c92b86ca7f19368d1c68f7e3578b497c53c2bad5c56010c`, matching
the acceptance build record. The breakpoint script is preserved as `irq8.gdb`.

Observed at the breakpoint:

- `CMOS_PROBE phase1=0 fired=0`
- `RTC_IRQ fired_before=0 cfg=0x134 cmp=0x30057ed`

Thus IRQ8 does reach `f14a_irq_rtc0` with the fired counter initially zero and
the channel enabled. A subsequent diagnostic must inspect the post-reinit and
endstate values; this receipt does not explain the later panic by itself.
