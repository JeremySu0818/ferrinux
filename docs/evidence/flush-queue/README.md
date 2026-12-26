# Flush queue recheck evidence (partial)

Verified differential revision: `c108c25556df36fffb760e878a971542abf660f1`.
Earlier implementation base: `fd7494603a62e9e5ed8638c873e6a4bd4f679756`.
Reference: Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` (v7.3.9).
Active obligation: `flush`; this is not an acceptance record.

## Scope and prediction

Upstream `flush_all_cpus_locked` (mm/slub.c:4077-4104) has two loops. The
first initializes and queues `slub_flush[cpu].work`; it does not call the
handler. The second calls `flush_work` for each non-skipped online CPU.
`flush_cpu_sheaves` then runs `pcs_flush_all` on that work item's CPU.
`kmem_cache_shrink` calls `flush_all` before `__kmem_cache_do_shrink`;
`slub_cpu_dead` separately drains a removed CPU through
`__pcs_flush_all_cpu`.

The previous Rust driver called `flush_cpu_sheaves` in the first loop. The
distinguishing input is a cache with nonempty main sheaves on online CPUs 0
and 2, an unused online CPU 1, and a populated offline CPU 3. With workers
paused after the first loop, Linux predicts pending work and unchanged
sheaves on CPUs 0 and 2, a skip on CPU 1, and no visit to CPU 3. The old Rust
predicts that CPUs 0 and 2 have already been drained. The owner is each
per-CPU work item and its sheaf slots; node shrink must wait for the second
loop.

## Implementation

- `rust/kernel/workqueue`: added the named per-CPU constructor and the
  `WQ_MEM_RECLAIM` flag. `slub_flushwq` uses `WQ_PERCPU | WQ_MEM_RECLAIM`
  and the baseline default `max_active`.
- `rust/mm/slub/src/flush.rs`: embedded `work_struct` in the C-ordered flush
  slot, added a scoped two-loop batch, real `queue_work_on`/`flush_work`
  dispatch, target-CPU callback context, and error cleanup. The high-level
  safe drivers consume the batch before releasing their borrows.
- `rust/mm/slub/src/shrink.rs`, `free.rs`, and the x86 late-init caller were
  updated to use/record the queued path. RCU's original public signature is
  preserved; its handler needs no model context.
- The dynamic `alloc_workqueue` failure leg is not represented by the
  statically backed model queue. This remains an open model gap, not a claim
  of allocation parity.

## Discriminating and recovery checks

The paused-worker test (`flush_batch_pauses_workers_and_dead_cpu_drains_separately`)
observes:

- after queueing: CPUs 0 and 2 pending, CPU 1 skipped, CPU 3 not queued;
  sheaf sizes remain 1 and slab `inuse` remains 4;
- after `flush_work`: CPUs 0 and 2 drain, `inuse` becomes 2, and CPU 3 remains
  pending in its own sheaf;
- after `slub_cpu_dead(3)`: the removed CPU drains separately and `inuse`
  becomes 1.

A deliberate mutation that executed `flush_cpu_sheaves` in the first loop
failed this test at the predicted observation (`left: 0`, `right: 1`). The
file was restored byte-for-byte and both new regressions passed again.

The second regression (`flush_batch_error_cancels_later_workers_and_retries`)
fails CPU 0 with an invalid spare while CPU 2 is queued. It verifies that the
error return leaves no pending work, preserves CPU 2's sheaf, restores the
failed CPU 0 slots, and permits a repaired retry through the production
caller.

## Commands and results

- Baseline before editing: `cargo test --locked -p slub --test flush_tests`
  (15 passed) and `cargo test --locked -p workqueue --test pool_tests`
  (15 passed).
- `cargo test --locked -p slub --test flush_tests`: 17 passed.
- `cargo test --locked -p workqueue --tests`: 16 pool tests plus 3 layout
  tests passed.
- `cargo test --release --locked -p slub --test flush_tests`: 17 passed.
- `cargo fmt --check -p slub -p workqueue`: clean.
- `cargo clippy --locked -p slub -p workqueue --all-targets`: clean.
- `MIRIFLAGS=-Zmiri-ignore-leaks cargo +nightly miri test --locked -p slub
  --test flush_tests`: 17 passed. The fixture intentionally leaks its backing
  allocations; existing integer/exposed-provenance warnings remain visible.
  The final full-suite log is `flush-miri-final.log.gz`.
- `python3 tools/tests/context.py --exercise docs/evidence/flush-queue/workspace-final.log.gz`:
  **1824 passed**, exit 0. The original compressed log is retained beside this
  record; earlier workspace logs are preserved as intermediate attempts.
- `FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64
  cargo run --locked -p xtask -- build --milestone flush-queue-20261226c
  --record build-record-flush-queue-20261226c.json`: final build succeeded.
- `FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64
  cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin`: final
  verify succeeded. Image SHA-256:
  `0307fcc3dfa764c96db23196b07929c5353221e4198d51f24d38d9bde73f1970`.
- `FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64
  bash tools/tests/run_matrix.sh flush-queue-20261226c`: **20/20 checks passed**,
  with one attempt and `reached-model` for every boot. See
  `matrix-final-summary.txt`, `matrix-final-attempts.txt`, and the complete raw
  `matrix-final-logs.tar.gz` archive. The earlier a/b images and records remain
  as intermediate attempts; `c` is the final source snapshot.
- `FERRINUX_ID=flush bash tools/oracle/reclaim/run.sh`: **25 scenarios passed**,
  with byte-identical C and Rust dumps and identical Linux/Rust JSONL. The new
  `fl-paused-queue` case records pending `1`, main `27`, spare `0`, and RCU `0`
  on CPUs 0, 1, and 2, with no CPU 3 paused witness. See `differential.log` and
  the compressed `linux-observations.jsonl.gz` / `rust-observations.jsonl.gz`.
  The legacy slub-init (22), backing (4), SMP (7), offline (6), workqueue (19),
  and RCU (14) runners also passed. A deliberate inline mutation of the C
  queue stub changed the paused main size from `27` to `0` and was rejected;
  the restored queued stub passed the differential again. The Rust observer
  runs at each individual `flush_work` entry, and the paused scenario also
  passed under Miri (`paused-queue-miri.log.gz` and dump archive).
- `python3 tools/tests/context.py --verify flush docs/evidence/flush-queue/verify-flush.log -- tools/oracle/reclaim/run.sh`
  passed at revision `c108c25556df36fffb760e878a971542abf660f1`: the committed
  harness independently ran both sides and matched all internal and external
  observations. The original log is `verify-flush.log`.

## Open gates / next action

Real SMP worker scheduling and CPU-hotplug interleavings and dynamic `flushwq`
allocation failure remain unobserved. The paused-queue C differential is now
covered by the case above. `flush`, `workers`, and `offline` stay `recheck`.
Next: pursue real SMP worker/hotplug scheduling and dynamic `flushwq`
allocation failure; do not claim closure from the serialized differential.
