# Deferred net_ratelimit reset logging

Status: bounded route producer and deferred reset path implemented and
differentially verified on image `5b36a0fb…`. The RAR0 candidate on image
`49681702…` passes `xtask verify`, workspace 2468 tests (job `60bff07f4116`),
and a 13-line live DIFF-PASS with matching QEMU-monitor RAR0 readback; standard
Q35 matrix job `d18dc867dc73` passed 20/20 with all boots on attempt 1. General console offload, IRQ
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

- Current RAR0 candidate: focused RAR register tests pass 2/2 and route tests
  pass 9/9 in debug and release, with Clippy and formatting checks clean.
  Workspace job `60bff07f4116` passed **2,468 tests** with zero failures or
  ignored cases. Build job `68016b8cb383` produced image `49681702…` and passed
  `xtask verify`. Live probe jobs `870850365bac` and `70bd85c1b5f2` produced a
  **13-line DIFF-PASS** and identical QEMU-monitor RAR0 values (`RAL=0x00000002`,
  `RAH=0x80004200`); standard Q35 matrix job `d18dc867dc73` passed 20/20 with all boots on attempt 1.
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

The registry models route-visible device state. The current candidate adds an
optional route-MAC writer for the probed Intel ifindex: it validates the request,
writes RAR0 through the existing BAR0 `ProbeIo` adapter, reads the address back,
and publishes the registry only after a successful matching readback. Other
ifindices retain registry-only behavior. Writer errors and readback mismatches
preserve the previous registry address.

Live Intel MTU ranges and other route attributes, route-cache reset,
XDP program attachment, extended-ACK producer messages, mixed kernel-ACK/user
datagram ordering, and general route operations remain open. Source review of
`netif_set_mac_address` found that its `NETDEV_CHANGEADDR` path flushes ARP
neighbours and bumps the IPv4 route generation, with IPv6 neighbour/GC and link
notifications; it does **not** call `dev_deactivate`, `qdisc_reset`, or a TX-queue
reset. Rust has no real IPv4 FIB/route-cache or socket destination-cache producer
to drive that reset through a live consumer, so no route-cache reset is claimed
and no TX reset is invented. The live differential covers one valid MAC
transition and its monitor readback; it does not establish route-cache reset,
other RAR entries, or general hardware parity. The event adapter runs after the send syscall rather than reproducing every
console-offload and IRQ-contention interleaving. `nanosleep` is a bounded
jiffies spin, not a hrtimer/scheduler implementation. Full RCU/IRQ/online/SMP
parity, user namespaces, LSM/audit, and the other pre-existing foundation gates
remain open.
