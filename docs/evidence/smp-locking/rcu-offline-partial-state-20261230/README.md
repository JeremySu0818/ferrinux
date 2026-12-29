# Partial idle-dead validation — 2026-12-30

Base: `e2ee2241926e9ea66192b732c6850a3b988f4aaa`. Pinned Linux:
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` (`v7.3.9`).

## Counterexample and repair

The pinned walk reports the outgoing CPU at `CPUHP_AP_OFFLINE` (85), changes
its state to `CPUHP_AP_IDLE_DEAD` (84), migrates callbacks on the control CPU,
and updates the online count at `CPUHP_RCUTREE_PREP` (43). The Rust owner
handled the report/migration boundary only when the walk reached state 85. A
caller entering at state 84 with a fresh owner and a started source therefore
returned `Ok(())` after marking the CPU offline without performing those RCU
operations. `before.log` preserves that result.

`CpuhpRcuOwner::validate_at` now receives the entry state while the default
implementation preserves the existing basic validation contract.
`RcuOfflineOwner` rejects entry below the report, migration, or count-update
boundary when the corresponding completed step has not been recorded. The
check runs before any mask or callback mutation and returns
`CpuhpInvalidState(previous)` for the inconsistent partial state. This is a
fail-loud guard, not a claim that every valid interrupted transition can be
resumed.

The focused target passes eight tests. Complete SLUB debug and release each
pass 393 tests. The fresh `workspace.log.gz` exercise passes 2,155 tests with
the expected base, pin, and staged inputs. Payload build job `e12b80b7f974`
exited `0`; the image and build record both hash to
`89da8f6a6daa3baa8758d056e1538d1643f8b4c7bac0a33c0a1a332e8961c389`.
`payload-verify.log` records a successful `xtask verify`, and the 19 warning
lines match the prior baseline exactly. Matrix job `d3e235c96beb` passed 20/20
and its eight logs passed the late-stage audit, but a comment-only Rust
correction changed the input after launch. It is preserved as
`stale-matrix-job.json`, `stale-matrix.log`, and `stale-matrix-logs.tar.gz`
and is not final verification. The corrected-source `workspace-final.log.gz`
exercise passes 2,155 tests, and `release-final.log` passes 393 SLUB tests.
Final payload build job `de4fbd2dd1de` exited `0`; the image and build record
both hash to `3608939ec4abdb615e586212e1ec6b6506b8fa6afc69e07531b85f528157b349`.
`payload-verify.log` records a successful `xtask verify`, and the 19 warning
lines match the prior baseline exactly. Final matrix job `a7d1d4f73907`
exited `0` with `pass=20 fail=0`; all eight boots were first-attempt and every
log contains the W+X (1295-page), `Run /init`, and completion records.
`matrix-final-audit.txt` records the independent audit. `matrix-final-logs.tar.gz`
preserves the 48-entry raw directory (SHA256
`4c5987ff6b2505866eed47fd83f51b661245ae14e8dcee45842660277f7b8e3a`).

## Remaining gates

A live payload offline entry point and initialized task-pool/hotplug caller,
valid interrupted-transition recovery, architecture online-mask/IRQ handoff,
real scheduler/IRQ interleaving, CPU migration/hotplug, and the pre-existing
W+X parity gap remain open. The `smp`, `offline`, `grace`, `task`, `irq`, and
`flush` obligations stay **recheck**.
