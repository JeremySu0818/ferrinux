# Interrupted offline recovery — 2026-12-30

Base: `22a9684263e6c804081c39ac0f049b3c4906c6bd`. Pinned Linux:
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` (`v7.3.9`).

## Counterexample and repair

An injected migration unwind leaves the outgoing report committed and the
CPUHP state at `CPUHP_AP_IDLE_DEAD` (84), with callback migration incomplete.
The previous validation rejected the retry with `CpuhpInvalidState(84)` even
though this is a valid recovery point. `before.log` preserves the injected
unwind and the failed retry.

`CpuhpRcuOwner` now exposes phase queries for callback migration and the
online-count update. `RcuOfflineOwner` permits the exact recoverable boundaries:
state 84 may resume migration and state 42 (the position left by
`cpuhp_next_state` at `CPUHP_RCUTREE_PREP`) may resume the count update. Lower
inconsistent states still fail before mutation. Recovery runs after the
architecture online-mask/outgoing-IRQ transition and before the callback walk,
with destination IRQ restoration scoped to migration.

The focused target passes ten tests, including interrupted migration and
interrupted count-update retries. Complete SLUB debug and release each pass 395
tests, the fresh `workspace.log.gz` exercise passes 2,157 tests, and all 40
tooling tests pass. Payload build job `3a6c5c149b34` exited `0`; the image and
build record both hash to `5072283cc64be871aeaf6a7b162217e8c03d1596f2505b85a7788a3f39c6bd76`.
`payload-verify.log` records a successful `xtask verify`, and the 19 warning
lines match the prior baseline exactly. Matrix job `b845845d90c0` exited `0`
with `pass=20 fail=0`; all eight boots were first-attempt and every log contains
the W+X (1295-page), `Run /init`, and completion records. `matrix-audit.txt`
records the independent audit. `matrix-logs.tar.gz` preserves the 48-entry raw
directory (SHA256 `3eef7fafe51834d1f98558170aa91aa4d8a63d7f5ea810d6b86272c907bbd028`).

## Remaining gates

A live payload offline entry point and initialized task-pool/hotplug caller,
architecture online-mask/IRQ handoff, real scheduler/IRQ interleaving, CPU
migration/hotplug, and the pre-existing W+X parity gap remain open. The `smp`,
`offline`, `grace`, `task`, `irq`, and `flush` obligations stay **recheck**.
