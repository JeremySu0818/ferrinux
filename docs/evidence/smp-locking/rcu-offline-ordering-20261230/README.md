# RCU offline ordering and recovery — 2026-12-30

Base: `172ee45633aa30e8562091208ca60059ab3b933b`. Pinned Linux:
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` (`v7.3.9`).

## Counterexamples

The owner walk originally reported the outgoing CPU before the AP teardown
callbacks and migrated callbacks after the complete control-CPU walk. The
pinned sequence is instead: AP teardown through state 86, the outgoing idle
report at `CPUHP_AP_OFFLINE` (85), callback migration on the control CPU, then
the lower control callbacks including `CPUHP_RCUTREE_PREP` (43).
`ordering-before.log` records the observed wrong sequence
`report, ap, dead, control, slub, migrate`.

A later control-callback failure also exposed a recovery error: the first call
committed the outgoing report and online-count update, but the next call with
the same owner rejected the now-unstarted outgoing CPU with
`RcuCpuUnavailable(1)`. `retry-before.log` preserves that failure.

A startup-only callback at `CPUHP_RCUTREE_PREP` was not rejected, although
rollback can invoke it and repeat the RCU count update. The pre-repair run
returned `Ok(())` instead of `CpuhpBusy(43)`; see
`startup-duplicate-before.log`.

## Repair

`rust/mm/slub/src/cpuhp.rs` now names the pinned transient states 84 and 85,
reports at the idle-dead boundary, and migrates callbacks before the lower
control-callback range. `RcuOfflineOwner` records completed report, migration,
and count-update steps so retrying the same transition owner does not repeat
them. A new offline/online cycle requires a fresh owner. Validation checks CPU
bounds and rejects either startup or teardown ownership of `CPUHP_RCUTREE_PREP`.

The focused target passes seven tests; see `focused-after.log`.
`focused-wrong-directory.log` retains an accidental invocation from the wrong
Cargo directory and is not a verification result.

## Verification and remaining gates

Job `815f2255d4fe` was an invalid launch from the repository root: it ran only
19 root tooling/decompress tests and did not include the kernel workspace or
SLUB. `invalid-root-workspace-job.json` and `invalid-root-workspace.log` preserve
that receipt; it is ACKed as reviewed but is not verification. The corrected
kernel-workspace job `413955954ba3` exited `0` with 2,154 passing tests; its
receipt and raw log are preserved as `workspace-job.json` and `workspace.log`.
The fresh `workspace-exercise.log.gz` exercise independently passed the same
2,154 tests with the expected base, pin, and staged inputs. `debug-after.log`
and `release-after.log` each pass 392 SLUB tests, and `focused-after.log` passes
all seven owner tests. Payload build job `a839d7d79dfd` exited `0`; the image
and build record both hash to `78e95ca6ef129f490a6e67f9451faf02869bc822695652495852893d1fb99976`.
`payload-verify.log` records a successful `xtask verify`, and the 19 warning
lines match the prior baseline exactly. QEMU matrix job `36f951af263e` is not
accepted as verification: its `reg-4096.log` was truncated to 130 lines and
lacked the W+X and `Run /init` records despite the 20/20 summary. The invalid
job, raw archive, and reproduction receipts are preserved. A first reproduction
used the wrong host QEMU 11.2.0 and is retained as `invalid-qemu-repro.runner`;
the pinned-QEMU reproduction completed with 397 lines. The raw reproduction
logs and metadata are preserved byte-for-byte in `repro-logs.tar.gz`, with the
runners kept separately. Fresh matrix job `39ef61810f54` exited `0` with
`pass=20 fail=0`; all eight boots were first-attempt and every log contains the
W+X (1295-page), `Run /init`, and completion records. `matrix-audit.txt` records
the independent audit. `matrix-logs.tar.gz` preserves the 48-entry raw directory
(SHA256 `08dc24fb4e04ed8bb4436124cf092b105750f8a57a264589d267abb9844c73d5`).

The live payload still lacks a production offline entry point and initialized
task-pool/hotplug caller. Architecture online-mask and IRQ handoff timing,
partial states at/after idle-dead, real scheduler/IRQ interleaving, CPU
migration/hotplug, and the pre-existing W+X parity gap remain open. The `smp`,
`offline`, `grace`, `task`, `irq`, and `flush` obligations stay **recheck**.
