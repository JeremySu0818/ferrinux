# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.

**Active ID `flush` remains in recheck.** The staged snapshot at base
`fd7494603a62e9e5ed8638c873e6a4bd4f679756` replaces the inline flush walk
with per-CPU `WorkqueueState` queueing and a second `flush_work` loop. The
production `kmem_cache_init_late` path publishes `slub_flushwq`; shrink,
RCU flush, offline sweep, and dead-CPU callers use the same driver.

Host evidence so far:

- `python3 tools/tests/context.py --exercise docs/evidence/flush-queue/workspace.log.gz`:
  **1824 passed**, exit 0; original log is staged.
- The paused-worker regression distinguishes the old inline implementation:
  a deliberate inline mutation failed with sheaf size `0` instead of `1`;
  the restored implementation passes both new flush regressions.
- `cargo fmt --check -p slub -p workqueue` and
  `cargo clippy --locked -p slub -p workqueue --all-targets` pass.
- Miri passes all 17 flush tests with `-Zmiri-ignore-leaks`; the fixture's
  intentional leaked backing and existing exposed-provenance warnings remain
  recorded, not hidden.
- `flush-queue-20261226a` image built and passed `xtask verify`; the pinned
  QEMU 11.1.4 matrix passed **20/20 checks with no retries**. Image SHA-256:
  `c91addb1a6acb406cb8b5581ac36368fabb92fd7f09e9d9ac5e5191900385f35`.
  Raw logs and the attempt ledger are under `docs/evidence/flush-queue/`.

Next: finish the independent staged review/check, update this state with the
tested revision, and commit the verified unit locally.
Do not close `flush`, `workers`, or `offline`: real SMP worker/hotplug
scheduling, dynamic `flushwq` allocation failure, and a paused-queue C
differential remain open. No push, publication, or deployment.

```sh
python3 tools/tests/context.py flush mm/slub.c:4077-4104 rust/mm/slub/src/flush.rs:617-640 rust/mm/slub/tests/flush_tests.rs:634-681
```
