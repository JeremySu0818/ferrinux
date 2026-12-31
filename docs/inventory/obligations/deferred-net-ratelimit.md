# Deferred net_ratelimit reset logging

Status: bounded route producer and deferred reset path implemented and
differentially verified on image `5b36a0fb…`; general console offload, IRQ
contention, scheduler, route, and SMP parity remain open.

## Implemented producer and ownership

`NETLINK_ROUTE` now has a real `RTM_SETLINK` producer in
`rust/net/core/src/rtnetlink.rs`.  `DeviceRegistry` dynamically owns the
loopback and probed Intel device records; per-fd `Vec<Vec<u8>>` queues own route
ACKs.  A request which changes the Ethernet MAC and then supplies invalid XDP
flags follows the pinned `do_setlink` modified/error path: the route-visible MAC
state is committed, the rate-limited link warning is produced, and the error ACK
contains the original request.  Interface selection, bounded name/address/XDP
parsing, MAC validation, success/capped ACK forms, and ACK-less user datagram
receives have focused regressions in `rust/net/core/tests/rtnetlink.rs`.

The route warning calls the existing process-wide `net_ratelimit()` with the
live `time_timer::get_jiffies_64()` counter.  Reset and link-warning events are
kept in emission order.  The payload drains them after both netlink send paths:
reset records use `printk_deferred` with an explicit severity, and the following
synchronous warning or shutdown flush emits them in ring order.

The missing `nanosleep` syscall is also connected.  It validates the complete
user `timespec64`, returns `EFAULT`/`EINVAL` on the pinned error paths, and
sleeps on the live jiffies counter.  Timer interrupts are enabled only for the
sleep interval and the entry interrupt state is restored before return; no
jiffies or clock value is synthesized.

## Evidence

- Final image `5b36a0fb0eea4b28d05c8d2871732a4041cf333fe37304da047c69a176d2d1d6`
  passed `xtask verify`; build job `ad669a31a879` passed and was acknowledged
  after raw-log and input-identity review.
- `final2-combined-differential.json`: the single MAC/XDP request window is
  identical after timestamp normalization (send 68, receive/ACK 88, error -22,
  ACK length 88, flags 0, sequence 1, PID 1).
- The burst/reset differential has 11 link warnings and one
  `net_ratelimit: 2 callbacks suppressed` notification on each side, identical
  normalized request/ACK/sleep/close markers, and reset-before-final-warning
  ordering.  The negative nanosleep control matches `-22`, `-22`, `-14`, `0`,
  and `0` for invalid seconds, invalid nanoseconds, null request, zero sleep,
  and 1 ms sleep respectively.
- Workspace exercise: 2,444 passed, zero failed/ignored, exit 0; original log
  `docs/evidence/smp-locking/route-deferred-20261231/workspace.log.gz` matches
  the staged object IDs.  Q35 matrix job `5b4612a639bd` passed 20/20 with all
  eight boots on attempt 1 and no retries; raw logs and comparisons are under
  `docs/evidence/smp-locking/route-deferred-20261231/matrix/`.

Raw reference/Rust logs, probes, initramfs hashes, build records, and the earlier
interrupt-disabled timeout attempt are under
`docs/evidence/smp-locking/route-deferred-20261231/`.

## Remaining boundaries

The registry models route-visible device state, not RAR0/MMIO programming or
route-cache/TX-queue reset.  Live Intel MTU ranges and other route attributes,
XDP program attachment, extended-ACK producer messages, mixed kernel-ACK/user
datagram ordering, and general route operations remain open.  The event adapter
runs after the send syscall rather than reproducing every console-offload and
IRQ-contention interleaving.  `nanosleep` is a bounded jiffies spin, not a
hrtimer/scheduler implementation.  Full RCU/IRQ/online/SMP parity, user
namespaces, LSM/audit, and the other pre-existing foundation gates remain open.
