# RCU slab overflow correction — 2026-12-28

Base implementation `435f1f49331a814e228e0c5cbeaf1079c42f20fd`;
pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
This is a focused correction, not closure of `smp`, `discard`, or `reclaim`.

Later staged changes on 2026-12-28 add deferred-continuation prevalidation and
post-`dec_slabs` preflight for both free and shrink callers. The receipts below
are historical for those later inputs; see
[`post-dec-deferred-preflight-20261228/summary.txt`](post-dec-deferred-preflight-20261228/summary.txt)
for the new repros, passing controls, and still-open full gates.

The later SharedSlub lock failure and CAS repair have separate before/after
Miri and workspace evidence in
[`shared-lock-20261228/`](shared-lock-20261228/README.md); that repair does not
close the real SMP/IRQ gates.

## Contract and counterexample

The pin's `free_slab` selects `call_rcu(&slab->rcu_head, rcu_free_slab)`
for `SLAB_TYPESAFE_BY_RCU` at `mm/slub.c:3565-3566`. `call_rcu` returns
`void` (`kernel/rcu/tree.c:3299-3303`), and `rcu_segcblist_enqueue` has no
capacity error (`kernel/rcu/rcu_segcblist.c:330-338`). `__slab_free`
commits the freelist and node transition before `discard_slab` reaches
that enqueue (`mm/slub.c:5801-5905`).

The distinguishing input is a two-object TYPESAFE slab with one object
already freed and 32 callbacks in the model's inline queue. Freeing the
last object must produce `inuse=0`, the second object at the freelist head
linked to the first, removal from the partial list, one fewer slab and
one RCU-owned continuation. The pages stay charged and slab-backed until
the grace period. The old Rust code instead returned `RcuQueueOverflow`
before those effects. The shrink caller had a separate pre-detach
headroom rejection for the same artificial bound.

## Implementation

- Removed the early RCU-capacity rejection from `__slab_free`.
- `RcuQueue::defer_slab` uses the inline array only while it is empty of
  continuations and has room. At capacity it appends the detached slab to
  the existing slab-owned `slab_list` continuation, preserving FIFO order
  and the awaited grace-period stamp.
- Removed the redundant pre-detach RCU headroom check from
  `__kmem_cache_do_shrink`; its full-slab validation remains intact.
- The bounded inline storage for sheaf/deferred callbacks remains a
  recorded model limit. It is not used to reject an already committed
  slab discard.

## Reproduction and verification

The test-first reproductions are retained as `before.log.gz` and
`shrink-before.log.gz`: both failed with `RcuQueueOverflow` at the expected
last-free/shrink transition. `rcu-tests.log.gz` retains the subsequent old
expectation failure; `rcu-tests-after2.log.gz` records the corrected 13/13
RCU target.

The following commands passed on the corrected candidate:

```sh
cargo test --locked -p slub
cargo test --release --locked -p slub
cargo fmt --check -p slub
cargo clippy --locked -p slub --all-targets
bash tools/oracle/slub-init/run.sh
bash tools/oracle/reclaim/run.sh
bash tools/oracle/smp/run.sh
bash tools/oracle/offline/run.sh
```

Debug and release each passed **264 tests across 27 targets**, with zero
failures. The raw logs are `slub-debug.log.gz` and `slub-release.log.gz`;
Clippy is `slub-clippy.log.gz`.

The pinned oracle results are independent of the host unit assertions:
SLUB init passed **2,583 identical dump lines**, reclaim passed **25
scenarios byte-identical**, SMP passed **7 scenarios byte-identical**, and
offline passed **6 scenarios byte-identical**. Their complete logs are
`oracle-slub-init.log.gz`, `oracle-reclaim.log.gz`, `oracle-smp.log.gz`, and
`oracle-offline.log.gz`.

## Payload and QEMU

The corrected source built with:

```sh
cargo run --locked -p xtask -- build --milestone smp-rcu-overflow-20261228 \
  --record build-record-smp-rcu-overflow-20261228.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
FERRINUX_QEMU=../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh smp-rcu-overflow-20261228
```

`dist/build-record-smp-rcu-overflow-20261228.json` records image SHA-256
`e9abac6c78e622d58983f20e4a96eb14f7e0570822251193cf5e27297eb5885b`;
the image digest was unchanged after the matrix. Image verification passed.
The matrix passed **20/20 with zero failures and one attempt per boot**;
all eight boots reached the model and emitted the completion sentinel.
Raw evidence is `payload-build.log.gz`, `qemu-matrix.log.gz`, and
`qemu-matrix-logs.tar.gz`.

## Direct overflow differential

A scratch corpus used a 1,024-byte TYPESAFE cache and 160 allocations across
40 data slabs, with the sheaf lock pre-held during the bulk free. It produced
**48 queued slab callbacks**, exceeding the 32-entry inline model array. The
pinned C oracle and the Rust production mirror produced **530 identical dump
lines** (`BYTE-IDENTICAL`), including all 48 `W slab` entries. The scenario,
both dumps, complete log, and reproducer are retained as
`overflow-scenarios.txt`, `oracle-overflow-c-dump.txt.gz`,
`oracle-overflow-rust-dump.txt.gz`, `oracle-overflow.log.gz`, and
`run-overflow-oracle.sh`.

A second scratch corpus pre-filled the backlog and then shrank a TYPESAFE
cache with an empty partial slab. It produced **52 queued slab callbacks** and
**547 identical C/Rust dump lines**; the shrink echo was `s target512 0 1`.
Its scenario, dumps, log, and reproducer are `shrink-overflow-scenarios.txt`,
`oracle-shrink-overflow-c-dump.txt.gz`,
`oracle-shrink-overflow-rust-dump.txt.gz`, `oracle-shrink-overflow.log.gz`, and
`run-shrink-overflow-oracle.sh`.

The positive case was also challenged with a disposable drop-on-overflow
mutant. Linux retained 48 callbacks while the mutant retained 32; the oracle
reported `DETECTED` and showed the 16-entry divergence (`530` versus `514`
lines). The negative-control log, mutant dump, reproducer, and patch are
`oracle-overflow-mutant.log.gz`, `oracle-overflow-mutant-rust-dump.txt.gz`,
`run-mutant-oracle.sh`, and `overflow-mutant.patch.gz`.

The shrink case had a matching negative control: reintroducing only a
pre-detach capacity rejection made the disposable mirror fail at
`s target512` with `RcuQueueOverflow` (exit 101), while the corrected mirror
passed. Its log, reproducer, and patch are `oracle-shrink-overflow-mutant.log.gz`,
`run-mutant-shrink-oracle.sh`, and `shrink-overflow-mutant.patch.gz`.

## Internal and external observations

The free regression checks the actual freelist chain (`1 -> 0`), zero
inuse, partial removal, slab counters, a 33-entry pending queue whose
last entry is the slab, grace-period release, and reuse of PFN 955 by a
later `new_slab`. The shrink regressions cover both an empty queue and a
full queue, plus three distinct empty slabs at capacity; the latter
checks continuation order and one final release per PFN.

For the external consumer, Linux `kmem_cache_free` has no error return;
the corrected Rust `Result::Ok` is the model counterpart of that void
return. The pages are not released before the grace period, and the later
allocation observes the released page. Existing pinned C/Rust oracle
dumps agree on the covered allocation/free and callback sequences. No
live SMP, IRQ-interleaving, or hardware execution claim is made here.

## Replay and Miri handoff

From this directory run each of the four `run-*.sh` scripts with Bash.
They recreate the corpus, check it against the retained input and export
only the Rust tree at `020d2e1d` to fresh temporary storage. Each negative
control applies its own retained patch there. Replays produced 530 and
547 matching lines. The free mutant delivered only 32 of 48 callbacks
and the shrink mutant failed at `s target512` with RcuQueueOverflow.

The staged free_tests log passed 20/20 under Miri with no skips. Job
`413660b342f8` also requested rcu_tests and shrink_tests. This record
makes no claim for those targets until their final receipts are checked.

## Remaining gaps

Sheaf and deferred-queue capacity errors, real RCU quiescence, live
per-CPU scheduler/IRQ callers, and remaining Miri coverage stay open for their respective
rows. Payload build/image verification and the pinned QEMU matrix passed
as recorded above. The `smp` ownership split and all original closure
gates remain open.
