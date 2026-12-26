# Current state

**Incomplete.** Linux v7.3.9 at
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in ../ferrinux-ref/linux.

**Active ID `flush` remains in recheck.** Commits `b053578` and `c108c25`
landed per-CPU `WorkqueueState` queueing, a second `flush_work` loop, and the
paused-queue C differential with its observer-ordered Rust mirror. The
production `kmem_cache_init_late` path publishes `slub_flushwq`; shrink, RCU
flush, offline sweep, and dead-CPU callers use the same driver. The committed
revision `c108c25556df36fffb760e878a971542abf660f1` passed the formal
25-scenario differential verifier.

Host evidence so far:

- `python3 tools/tests/context.py --exercise docs/evidence/flush-queue/workspace-final.log.gz`:
  **1824 passed**, exit 0; original log is staged.
- The paused-worker regression distinguishes the old inline implementation:
  a deliberate inline mutation failed with sheaf size `0` instead of `1`;
  the restored implementation passes both new flush regressions.
- `cargo fmt --check -p slub -p workqueue` and
  `cargo clippy --locked -p slub -p workqueue --all-targets` pass.
- Miri passes all 17 flush tests with `-Zmiri-ignore-leaks`; the fixture's
  intentional leaked backing and existing exposed-provenance warnings remain
  recorded, not hidden.
- Final `flush-queue-20261226c` image built and passed `xtask verify`; the
  pinned QEMU 11.1.4 matrix passed **20/20 checks with no retries**. Image
  SHA-256: `0307fcc3dfa764c96db23196b07929c5353221e4198d51f24d38d9bde73f1970`.
  Raw logs and the attempt ledger are under `docs/evidence/flush-queue/`.
  The complete final Miri flush suite also passed all 17 tests.
- `FERRINUX_ID=flush bash tools/oracle/reclaim/run.sh` passed **25 scenarios**
  with identical C/Rust dumps and JSONL, including the new paused-queue case;
  all six legacy oracle runners also passed.
- `python3 tools/tests/context.py --verify flush docs/evidence/flush-queue/verify-flush.log -- tools/oracle/reclaim/run.sh`
  passed at `c108c25556df36fffb760e878a971542abf660f1`; the original log is
  staged as `docs/evidence/flush-queue/verify-flush.log`.

Next: pursue real SMP worker/hotplug scheduling and dynamic `flushwq`
allocation failure. Do not close `flush`, `workers`, or `offline` from the
serialized differential.
No push, publication, or deployment.

```sh
python3 tools/tests/context.py flush mm/slub.c:4077-4104 rust/mm/slub/src/flush.rs:634-657 rust/mm/slub/tests/flush_tests.rs:634-681
```
