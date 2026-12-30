# SLUB offline RCU callback bridge — 2026-12-30

Status: partial unit; `smp` remains active/recheck.  This does not claim complete
RCU, SMP, online/IRQ, uevent, or type-2 parity.

## Contract and mismatch

Pinned `rcutree_migrate_callbacks` (`kernel/rcu/tree.c:4523-4571`) migrates the
outgoing CPU's RCU callback list to the control CPU before the lower CPUHP down
walk.  SLUB deferred reclamation also has per-CPU callback queues.  The existing
`RcuOfflineOwner` migrated only the GP machine's lists; the SLUB queue migration
helper was reachable through `rcu_barrier`, but was not called by the offline
owner.  A queued slab or sheaf could therefore remain owned by an offline CPU
until a later barrier instead of following the pinned offline transition.

The bridge adds a required second owner operation, `migrate_slub_callbacks`, at
the same two migration boundaries.  The live owner allocates a fresh barrier ID,
calls the existing lossless SLUB queue migration, and sets `callbacks_migrated`
only after both legs succeed.  A failed SLUB preflight leaves the transition
retryable and records `last_error`; it does not mark the GP leg as a reason to
skip the queued work.  The destination IRQ guard remains alive across both legs
with an explicit stable-cell/disjoint-field safety invariant.

## Verified results

- `workspace-RUN.log.gz`: exit 0, **2,270 passed**.  The staged Rust input
  identity was checked against the final index.
- `cargo test --locked -p slub --test smp_offline_owner`: **12 passed**, including
  a real deferred-slab migration and an injected SLUB-leg failure followed by a
  successful retry with the same slab callback.
- Full `cargo test --locked -p slub`: all SLUB tests passed.
- Build `rcu-offline-bridge-work-20261230`: image
  `21ac97652402b539d3158e0896bb715c337b9a36238ac44dbf92f2da36ce69e9`;
  `xtask verify` passed.  Build record: `build-record.json`.
- The running `repro_remove_state.py` differential matches the pinned reference:
  possible `0x7`, present `0x7 -> 0x5 -> 0x7`, online `0x7 -> 0x5`, QMP
  remove/re-add events, and both offline and hot-add messages.  Raw logs are
  `running-{reference,rust}-{qmp,serial}.log`.
- Stopped SMP, interpreter, and root-bridge admission controls also match the
  reference; see `early-{reference,rust}-*.log`.
- SLUB Clippy has zero diagnostics, and payload Clippy has the same normalized
  44-diagnostic multiset as the isolated HEAD baseline.  See
  `clippy-comparison.txt`.

## Matrix and remaining gates

Final Q35 matrix job `4a0ac5e7ab6d`: exit 0, **20/20 DIFF-PASS**.  All eight
boots reached the model on attempt 1, all 20 comparison files contain DIFF-PASS,
and every metadata record names image `21ac9765…`.  Raw evidence is under
`matrix/`; `matrix-job.json`, `matrix-driver.log`, and `inputs.txt` preserve the
command and tested-input identity.  `verify-bridge.log` records the successful
image verification.

Still open: full RCU grace-period and callback-lifetime verification across
SMP/IRQ interleavings, production netlink uevent/MODALIAS, complete online/IRQ
handoff, the unsafe type-2 raw-NULL upstream mismatch, uncontrolled early-boot
timing, and the other MPS/MADT/SMP obligations.  The bridge does not close those
gates.

## Post-uevent running check — 2026-12-30

On image `d56f5c5d34cd…`, the running `repro_remove_state.py` differential
again matches the pinned reference: possible `0x7`, present `0x7 -> 0x5 -> 0x7`,
online `0x7 -> 0x5`, QMP remove/re-add events, and both offline and hot-add
messages.  Timing differs and is not normalized.  Raw logs are
`post-pci-{reference,rust}-{qmp,serial}.log`; `post-pci-inputs.txt` records the
image, payload and scope.  This is only a running remove/reinsert check: full
SMP/IRQ/RCU interleaving and successful hot-add remain open.
