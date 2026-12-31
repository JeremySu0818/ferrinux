# Deferred net_ratelimit reset logging

Status: blocked prerequisite evaluation; no reset differential or deferred
console parity is claimed.

The bounded timeout implementation has a persistent `net_ratelimit_state` and
emits reset events through the existing warning sink.  A faithful reset probe
cannot be produced by repeating negative timeout sets alone: after ten allowed
warnings, the per-call-site `warned < 10` guard stops calling
`net_ratelimit()`, so it generates no additional missed callbacks and no reset
notification.  No other implemented network consumer currently drives the same
state.

Required next work is therefore two independent pieces, not a fabricated
counter or a hard-coded reset line:

1. Connect a real `net_ratelimit()` consumer with observable suppression and
   interval reset, preserving its message text and ordering.
2. Implement the pinned `printk_deferred` path: `LOGLEVEL_SCHED` becomes the
   default message level, the record is stored immediately, and legacy console
   output is deferred until the appropriate flush rather than synchronously
   emitted by the reset callback.

The existing printk ring/console code has a synchronous `printk_emit` path but
no deferred store/flush seam.  In this tree `LOGLEVEL_DEFAULT` is the `u8` value
8 and `vprintk_store` maps it to `MESSAGE_LOGLEVEL_DEFAULT` (4); the deferred
implementation must preserve that level mapping, store the record without
advancing the console sequence, and let a later real flush emit it in ring
order.  IRQ-save/trylock contention and SMP behavior remain separate gates.  Do
not claim reset parity from the existing three-warning probe or from host-only
rate-limit tests.

Follow-up source review on 2026-12-31 found no independent producer to add.
The payload still calls `net_ratelimit()` only from `f_negative_timeout_warning`,
whose per-call-site `warned < 10` guard matches pinned `sock.c`; the other pinned
call sites examined require unimplemented qdisc, link-change, or bad-offload
paths. User-namespace creation also has no payload `unshare`/`clone` producer and
requires credential allocation, ucounts, LSM, sysctl, and procfs map storage.
These blockers remain open; the bounded busy-poll option unit does not supply a
reset or namespace producer.
