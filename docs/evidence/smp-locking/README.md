# SMP locking legs of the SLUB slice

The focused [RCU slab overflow correction](rcu-slab-overflow-20261228/README.md)
records the 2026-12-28 detached-slab continuation fix and its remaining gates.

## Deferred queue retries and batch boundaries, 2026-12-28

Base `a60767b308e00cd44d6ac54653820a6ec79b88a8`, Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`. The
[archive](queue-a60767b.tar.gz) includes the two original probes, their
debug and release failures, and a replay script for a disposable Rust copy.
Run `bash /path/to/fx28/replay.sh` at its root. The script appends the probes
to the copied integration test. Run `bash /path/to/fx28/pin-batch.sh` from
the project root to reproduce the list experiment with pinned llist helpers.

- After node lock contention, IRQ election consumes the retry and subsequent
  object's coalesced wakeup. The old path returned one success and then zero
  while one object remained pending. Resuming an owned batch now reclaims
  IRQ work under the queue lock when the producer list is nonempty. The
  regression checks which slab is discarded on each pass. Its initial check
  looked for a live empty slab despite min_partial being zero. The corrected
  check observes removal and verifies that the second slab stays live until
  its own pass.
- Linux mm/slub.c:6552 detaches the entire sheaf list after object delivery.
  Inserting 3 after detaching 2 and 1 yields 2,1 on this pass and 3 on the
  next, with a fresh wakeup. The former single-entry handoff returned 3
  before 1. The new stack swaps under the queue lock on the first peek per
  election. A failed RCU handoff leaves its entry and tail in the owned
  stack. The retry test now crosses an actual election before draining the
  subsequent arrival. Both serialized and shared consumers use this path.

The pinned experiment checks list ordering and the empty-list predicate.
Failure retry is specific to the fallible Rust model. The queue capacity,
scripted delivery, batched kvfree and real interrupt integration remain open.

The [initial workspace run](workspace-queue-a60767b.log.gz) and
[handoff wrapper run](workspace-queue-final-a60767b.log.gz) each passed 1,874
tests. The [final staged run](workspace-handoff-a60767b.log.gz) passed
1,875 including the new independent sheaf retry target. SLUB debug and release passed 262 each. Clippy flagged unnecessary
mutable references at ten test call sites, including eight pre-existing
uses. Removing them left the production inputs unchanged. Formatting and
Clippy with warnings denied then passed. The SMP, offline, reclaim and
SLUB init oracle runners passed. The verified `smp-queue-20261228a` image
passed all 20 matrix checks on QEMU 11.1.4 on the first attempts. The image
digest was checked again after boot. Build warnings match the prior IRQ build.

Run `python3 -B -m unittest discover -s tools/tests -p 'test_*.py'` to check
the harness. All 39 tests passed, including an in-flight staging change,
nonzero exit propagation, restart discovery, exclusive logging, acknowledgement
and cleanup limits. The new handoff wrapper also ran the final defer suite
on an isolated staged checkout (37/37 under Miri), and replayed both original
probes successfully in both profiles. Notification delivery depends on the
host background shell. No external model was started for these tests.

The `--slub-smp --list-targets` preview selects the original six complete
targets plus `smp_sheaf_retry`. The new target fills the producer stack on
a second thread while an old batch is outstanding. Its initial test expected
the object overflow error. The sheaf-specific error is required and now
checked. The corrected case passed in debug, release and Miri. The original
suites are intact. The runner change adds target selection only.

Miri ran with `-Zmiri-ignore-leaks -Zmiri-preemption-rate=0.1`.
Five complete target logs contain 81 passes. The separate final defer run
rechecks 37 of those after the borrow cleanup. The independent target brings
the count to 82 passes across six completed targets, zero ignored.
The partial sheaf log is excluded from these totals.

## Live record atomic readers — 2026-12-27

Reproduction base revision `99d54e2acb420de6e8ce7e942e4e85080485fedb`;
implementation revision `c35abd9a7bb7b0aceeb363c04cb3a8d83db76c91`; pinned
Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.  This increment changes the two
`PageObj` union words reused by SLUB to atomic words without changing their
offsets, and adds a shared `FreelistRecord` view over the same live record.
Single-word `objects`/`inuse`/`frozen`/`freelist_head` readers use atomic
loads; pair consumers use the same zero-to-zero CAS transaction as writers.
The original model-based reader APIs remain available.

The distinguishing input starts at freelist `-1`, counters `{inuse=0,
objects=16}`, then publishes `(i, {inuse=i, objects=16})` with one CAS writer.
A two-load reader can observe `(i, {inuse=i-1, objects=16})`; a pair transaction
must expose only matching generations.  The regression also rejects a stale
CAS on the same record and checks that the rejected update leaves the live pair
unchanged.  The threaded regression drives `compare_exchange_freelist` through
a shared model reference while the reader uses the copied record view.

Reproduction and results:

- Apply `live-record-two-load.patch.gz` (for example, `gzip -dc ... | patch -p1`)
  in a disposable source-only copy and run
  `MIRIFLAGS='-Zmiri-ignore-leaks -Zmiri-preemption-rate=0.1' cargo +nightly
  miri test --locked -p slub --test freelist_atomic_tests
  record_readers_never_mix_generations -- --exact`.  The mutated reader fails
  with `left: 3`, `right: 4`; see `live-record-two-load-miri.log.gz`.
- Run `MIRIFLAGS='-Zmiri-ignore-leaks -Zmiri-preemption-rate=0.1' python3
  tools/tests/run_miri.py -p slub -t freelist_atomic_tests --log-dir
  /tmp/opencode/miri-smp-live-record-final3`.  The production target passes
  **6/6**, with zero ignored; see `live-record-miri-summary.txt`,
  `live-record-miri-results.json`, and `live-record-miri.log.gz`.
- `cargo test --locked -p slub` and `cargo test --release --locked -p slub`
  each pass **243 tests**; raw logs are `debug-after-asm-fix.log.gz` and
  `release-after-asm-fix.log.gz`.  `cargo clippy --locked -p slub --all-targets`
  and `cargo fmt --check -p slub` pass.  The 10 `buddy_obj_tests` and buddy
  Clippy/target checks pass; the full buddy formatter still reports its
  pre-existing 390-line diagnostic set, normalized-identical to the clean HEAD
  baseline (`buddy-fmt-baseline.log.gz` and `buddy-fmt-current.log.gz`), while
  both touched buddy files pass direct rustfmt checks.
- The staged workspace gate passes **1,851 tests** with zero failures; its
  original log is `workspace-live-record.log.gz` (only the two known unrelated
  warnings remain).
- The pinned SMP and reclaim dumps are byte-identical, the slub-init dump is
  identical across 2,583 lines, and the offline CPUHP core checks pass; see
  `smp-differential.log.gz`, `reclaim-differential.log.gz`,
  `slub-init-differential.log.gz`, and `offline-differential.log.gz`.

The release run initially exposed an independent inline-asm defect: a
zero-to-zero snapshot could allocate the pair pointer and the desired low word
to `rbx`, producing `lock cmpxchg16b` at address zero.  The failing release log
and GDB trace are retained as `release-before-asm-fix.log.gz` and
`release-asm-fault-gdb.log.gz`.  The pointer now has a dedicated `r8` register;
the exact release reproducer and both complete profiles pass after the fix.

These are host scoped-thread and model differentials, not proof of real SMP
scheduling or IRQ interleaving.  Non-pair record fields, live scheduler
callers, CPU hotplug execution, and the payload boot matrix for this increment
remain open.  The `smp` dependency row stays **recheck**.

## Shared detach caller — 2026-12-27

Follow-up implementation revision `9f9153a5bed7eb2159414f2b6fbec968ebd7e6cc`.
The follow-up makes `freelist_detach` (the `get_freelist_nofreeze` mirror) take
a shared `BuddyObjModel` borrow.  It still performs only the pair snapshot/CAS
and returns the detached chain; it does not invent sheaf, scheduler, or IRQ
state.  The new regression starts with `(freelist=3, inuse=5, objects=16)` and
repeatedly calls the production detach operation through a shared model
reference while a copied record view reads.  Only `(3, {5,16})` and the final
`(-1, {16,16})` pairs are legal observations.

Applying the same `live-record-two-load.patch.gz` mutation and running
`MIRIFLAGS='-Zmiri-ignore-leaks -Zmiri-preemption-rate=0.1' cargo +nightly
miri test --locked -p slub --test freelist_atomic_tests
detach_caller_never_exposes_torn_pair -- --exact` fails with a torn snapshot
`freelist=-1, counters=1048581` (the final head with the initial counters);
see `detach-two-load-miri.log.gz`.  The production target passes **7/7** with
zero ignored using `tools/tests/run_miri.py -p slub -t freelist_atomic_tests
--log-dir /tmp/opencode/miri-smp-detach-final`; see `detach-miri-summary.txt`,
`detach-miri-results.json`, and `detach-miri.log.gz`.

`cargo test --locked -p slub` and `cargo test --release --locked -p slub` each
pass **244 tests**; the staged workspace gate passes **1,852 tests**.
Clippy and formatting pass.  Raw logs are `debug-detach.log.gz`,
`release-detach.log.gz`, `clippy-detach.log.gz`, and
`workspace-detach-staged.log.gz`.
The SMP, reclaim, slub-init (2,583 lines), and offline CPUHP differentials pass;
see the corresponding `*-differential-detach.log.gz` files.  Real scheduler,
IRQ, non-pair record, hotplug, and payload-matrix gaps remain open, and `smp`
stays **recheck**.

## Final payload and Miri verification — 2026-12-27

The final six-target Miri run
`MIRIFLAGS='-Zmiri-ignore-leaks -Zmiri-preemption-rate=0.1' python3
tools/tests/run_miri.py -p slub -t sheaf_tests -t defer_tests -t
freelist_atomic_tests -t smp_ownership_tests -t flush_tests -t lock_tests
--log-dir /tmp/opencode/miri-smp-final-complete` passed **87/87**, with zero
ignored.  See `miri-smp-final-complete-summary.txt`,
`miri-smp-final-complete-results.json`, and
`miri-smp-final-complete-logs.tar.gz`.

The first matrix invocation used the host's QEMU **11.2.0** and failed all
eight boots with `FERRINUX-PANIC-MODEL: portprobe device-drift out of model
0x2`; those attempts are preserved in `matrix-smp-live-record-qemu11.2.0.log.gz`
and `matrix-smp-live-record-qemu11.2.0-logs.tar.gz`.  This is the documented
ATAPI identity drift, not a payload regression.  Repeating the matrix with the
same immutable image and the pinned binary
`FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64`
passed **20/20**; all eight boots reached the model on their first attempt.  See
`matrix-smp-live-record-q1114.log.gz` and
`matrix-smp-live-record-q1114-logs.tar.gz`.  The image SHA-256 remained
`34b66a7982aa92179b928f490c69eb2e8839966946b592d3cedede0f36a258cd`.
Target Clippy has the same 36 warnings as the clean baseline (25 in
`kernel-x86-64`); the host Clippy invocation is inapplicable to this `no_std`
crate and is retained only as an environment record.

These boots do not establish real SMP scheduling, IRQ interleaving, non-pair
record conversion, or CPU-hotplug execution.  Those gaps and the sheaf
ownership redesign remain open; `smp` stays **recheck**.

## Atomic page-type membership — 2026-12-27

`PageObj::page_type` is now an `AtomicU32`; `reset_mapcount` is the shared
buddy-free operation used by `free_pages_prepare`, and the SLUB membership
readers and architecture callers use explicit atomic loads/stores.  The pin's
`page_slab` uses `data_race(page->page_type >> 24)`, so this is the matching
representation rather than a new announcement-only guard.

The distinguishing input is a live `PGTY_SLAB` record read concurrently with
`reset_mapcount()` to `PAGE_TYPE_NONE`.  The old plain read/write is a data
race and was deliberately not executed under the safety gate.  The regression
uses a two-barrier handshake to observe `is_slab == true` before reset and
`false` after reset, then performs concurrent reset/read loops.  The focused
Miri target passes **8/8** with zero ignored (`page-type-miri-summary.txt`,
`page-type-miri-results.json`, and `page-type-miri.log.gz`).

SLUB debug and release each pass **245 tests**, the staged workspace gate passes
**1,853 tests**, and the buddy suite passes **154 tests**.  SMP, reclaim,
slub-init, and offline differentials pass.  Payload build/`xtask verify` and
the pinned-QEMU matrix pass **20/20**, with all eight boots reaching the model;
see `debug-page-type.log.gz`, `release-page-type.log.gz`,
`workspace-page-type-staged.log.gz`, `buddy-page-type.log.gz`,
`payload-build-page-type.log.gz`, `payload-verify-page-type.log.gz`,
`matrix-page-type-q1114.log.gz`, and `matrix-page-type-q1114-logs.tar.gz`.
The image SHA-256 is `a592af50a070dec951b9efe73edf593f5cc9a94d7f541988e55309cbaa4d7e4a`.
The final six-target Miri pool for page-type revision
`ed435acce43065259031823d802196034c919cdb` passed **88/88** with zero ignored
(`page-type-complete-summary.txt`, `page-type-complete-results.json`, and
`page-type-complete-logs.tar.gz`).  The later IRQ ownership revision has its
own focused 4/4 Miri result; it does not inherit this pool as proof.

Atomic membership does not itself provide slab reclamation or extend lifetime;
real scheduler/IRQ integration, other non-pair fields, and CPU hotplug remain
open, and `smp` stays **recheck**.

## IRQ ownership transition — 2026-12-27

`IrqWork::begin` now clears `PENDING` with an atomic compare-exchange so two
shared consumers cannot both enter the callback.  `finish` remains the pin's
compare-exchange that preserves a concurrent re-claim, and both operations
take `&self`; `run_deferred_work` uses the shared finish receiver.  The
per-CPU work-list owner is still required, and this does not make the deferred
object/sheaf queues or sheaf state shared.

Real-thread regressions cover one publisher, exactly one begin consumer, and
re-claim preservation through two deliveries.  The `irq-work` Miri target
passes **4/4** with zero ignored (`irq-work-miri.log.gz`).  SLUB debug and
release each pass **245 tests**, and the staged workspace gate passes **1,856 tests**.
SMP, reclaim, slub-init, and offline differentials pass.  Payload build and
`xtask verify` pass, and the pinned-QEMU matrix passes **20/20** with all eight
boots reaching the model; see `debug-irq-owner.log.gz`,
`release-irq-owner.log.gz`, `workspace-irq-owner-staged.log.gz`,
`payload-build-irq-owner.log.gz`, `payload-verify-irq-owner.log.gz`,
`matrix-irq-owner-q1114.log.gz`, and `matrix-irq-owner-q1114-logs.tar.gz`.
The image SHA-256 is
`4f9bc526ae6a06179dd6dcdb7b91d27684d5f809f1029f0cab5cc5242aebb534`.
The full six-target Miri pool for revision `5e32efa` also passed **88/88**
with zero ignored (`irq-owner-complete-summary.txt`,
`irq-owner-complete-results.json`, and `irq-owner-complete-logs.tar.gz`).
Deferred queue ownership, real scheduler/IRQ execution, other non-pair record
fields, and CPU hotplug remain open; `smp` stays **recheck**.

## Locked deferred queue ownership — 2026-12-27

`DeferredWork` now protects its queue state with an acquire/release lock and
uses owned delivery batches.  Object entries remain owned until their free
succeeds; a failed sheaf hand-off retains its processing owner across newer
arrivals.  `begin_delivery`/`finish_delivery` expose the same election used by
`run_deferred_work`.  This is a queue ownership fix, not a claim that
`SlubState` or the sheaf allocator is shared.

Real-thread regressions drain 64 objects from four producers exactly once and
verify failed-sheaf retention across new arrivals.  The defer suite passes
**26 tests** natively and **26/26** under Miri (`defer-locked-miri-summary.txt`,
`defer-locked-miri-results.json`, and `defer-locked-miri.log.gz`).  SLUB debug
and release each pass **247 tests**, and the staged workspace gate passes
**1,858 tests**.  SMP, reclaim, slub-init, and offline differentials pass.  Payload
build/`xtask verify` and the pinned-QEMU matrix pass **20/20**; see
`debug-locked-queue.log.gz`, `release-locked-queue.log.gz`,
`workspace-locked-queue-staged.log.gz`, `payload-build-locked-queue.log.gz`,
`payload-verify-locked-queue.log.gz`, `matrix-locked-queue-q1114.log.gz`, and
`matrix-locked-queue-q1114-logs.tar.gz`.  The image SHA-256 is
`a2332c937fbdb3b10c319ecb2d4a4a7e2ab9b90fc65b7082f4973e994d11bbbb`.
The full six-target Miri pool for revision `2bfce4b` passed **90/90** with
zero ignored (`locked-queue-complete-summary.txt`,
`locked-queue-complete-results.json`, and `locked-queue-complete-logs.tar.gz`).  Real scheduler,
IRQ execution, other non-pair record fields, and CPU hotplug remain open; `smp`
stays **recheck**.

## Serialized shared SLUB owner — 2026-12-27

`SharedSlub` owns `SlubState` and its buddy model under one acquire/release
lock and calls the unchanged production defer and drain operations.  No
reference into either object escapes a method; errors and unwinding release
the lock while retaining ownership.  This is a serialized ownership
foundation, not an SMP scheduler or a claim of parallel execution.

A real-thread regression runs four producers and the delivery consumer,
freeing every object exactly once and leaving both queues empty.  The defer
suite passes **27 tests** natively and **27/27** under Miri
(`shared-slub-miri-summary.txt`, `shared-slub-miri-results.json`, and
`shared-slub-miri.log.gz`).  SLUB debug and release each pass **248 tests**,
and the staged workspace gate passes **1,859 tests**.  SMP, reclaim, slub-init, and
offline differentials pass.  Payload build/`xtask verify` and the pinned-QEMU
matrix pass **20/20**; see `debug-shared-slub.log.gz`,
`release-shared-slub.log.gz`, `workspace-shared-slub-staged.log.gz`,
`payload-build-shared-slub.log.gz`, `payload-verify-shared-slub.log.gz`,
`matrix-shared-slub-q1114.log.gz`, and `matrix-shared-slub-q1114-logs.tar.gz`.
The image SHA-256 is
`d64c5150f762f7062f861f373c12023dc1f0846b84916f6a7a8fd82a2a310425`.
The full six-target Miri pool for revision `c12c17f` passed **91/91** with
zero ignored (`shared-slub-complete-summary.txt`,
`shared-slub-complete-results.json`, and `shared-slub-complete-logs.tar.gz`).  Per-CPU parallel
scheduler execution, sheaf allocator ownership, other non-pair record fields,
and CPU hotplug remain open; `smp` stays **recheck**.

## Atomic signed page refcount — 2026-12-27

The pin declares `atomic_t _refcount` (a signed `int`) in
`include/linux/mm_types.h:184-185`.  `page_ref_count` uses relaxed
`atomic_read`, while `set_page_count`/`init_page_count` use relaxed
`atomic_set` (`include/linux/page_ref.h:65-68,115-133` and
`include/linux/atomic/atomic-instrumented.h:20-68`).  The Rust mirror now
uses `AtomicI32` at the same offset 52, with `i32` accessors and relaxed
loads/stores; the architecture dirty-zero reader uses the accessor.  The
64-byte/16-byte-aligned `PageObj` layout is unchanged.

The pre-change shared-setter probe fails with Rust `E0596`
(`page-refcount-shared-setter-before.log.gz`); the corrected probe prints
`shared-refcount=-1` (`page-refcount-shared-setter-after.log.gz`).  A
source-derived C11 atomic harness around the actual pinned `page_ref.h`
observes `init=1`, `set7=7`, and `set_minus1=-1`; the corrected Rust output
matches those observations (`page-refcount-signedness-diff.txt`,
`page-refcount-linux-observations.txt`, and
`page-refcount-rust-observations.txt`).  The earlier unsigned observation
(`page-refcount-rust-unsigned-observations.txt`) is retained as the
superseded counterexample, not as final evidence.  The harness archive is
`page-refcount-oracle.tar.gz`; its C11 shim models atomic operations, while
machine ordering is separately pinned by the x86 atomic source and the
host concurrency claim is limited to Miri.

The focused regression passes **1/1** under Miri with zero ignored
(`page-refcount-miri-summary.txt`, `page-refcount-miri-results.json`, and
`page-refcount-miri.log.gz`).  Buddy debug and release each pass **155
tests**, and buddy Clippy passes (`buddy-debug-page-refcount.log.gz`,
`buddy-release-page-refcount.log.gz`, and
`buddy-clippy-page-refcount.log.gz`).  Buddy-free and buddy-alloc C/object
differentials pass **558** and **260** dump lines respectively; SMP,
reclaim, slub-init, and offline differentials also pass.  Payload build and
`xtask verify` pass, and the pinned-QEMU matrix passes **20/20** with all
boots reaching the model on the first attempt.  The image SHA-256 is
`b9696ba0b2266609c7fa76d2cb5bb131d87ae25a038a574c38ea372289c7463e`;
see `payload-build-page-refcount.log.gz`,
`payload-verify-page-refcount.log.gz`, `matrix-page-refcount-q1114.log.gz`,
and `matrix-page-refcount-q1114-logs.tar.gz`.

The staged workspace gate passes **1,860 tests** across 349 targets with
only the known unrelated warnings (`workspace-page-refcount-gate.log.gz`).
The caller-pool attempts hit the 600s limit and then stalled in
`object_free_corpus`; the preemption-disabled retry was also stopped.
Full `buddy_obj_tests` Miri remains unverified (`page-refcount-callers-timeout-logs.tar.gz`,
`page-refcount-callers-stuck-logs.tar.gz`, and
`page-refcount-callers-no-preempt-logs.tar.gz`). The other three caller
targets passed **1**, **16**, and **6** tests respectively.  A later direct
`object_free_corpus` retry was also bounded by SIGTERM after about two hours
of CPU without a result; see `object-free-corpus-timeout.txt` and
`object-free-corpus-timeout.log.gz`.  Runtime refcount
add/sub/freeze transitions, other non-pair
record fields, real per-CPU scheduling, and CPU hotplug remain open; `smp`
stays **recheck**.  A direct host `cargo check -p kernel-x86-64` is not a
valid no_std payload gate (it reports the existing unwinding-panic error);
the xtask payload build and verification above are the applicable gates.

## Explicit-CPU defer ownership — 2026-12-27

The pin resolves `this_cpu_ptr` to a per-CPU `deferred_percpu_work` and
its local preemption state.  The Rust wrappers previously could select
only the mutable global `current_cpu`.  `defer_free_on_cpu` and
`defer_rcu_sheaf_on_cpu` now select the target queue and accounting
directly; the current-CPU wrappers delegate to those same production
helpers.  `SharedSlub` exposes the corresponding explicit-CPU operations
and queue observations without changing `current_cpu`.  Its existing
state/model lock remains serialized; this is not an SMP execution claim.

The distinguishing case starts with `current_cpu = 1` and targets CPU 0.
The regressions verify that CPU 0 receives the object/sheaf entries while
CPU 1's current-queue observations remain empty, invalid CPUs fail with
`CpuOutOfRange`, and object-queue overflow restores the target preemption
depth.  The first sheaf add returns `true` because the sheaf queue itself
was empty; the shared `IrqWork` claim handles the already-pending object
work.  See `explicit-cpu-miri-summary.txt`,
`explicit-cpu-miri-results.json`, and `explicit-cpu-miri.log.gz`.

The defer suite passes **29 tests** natively and **29/29** under Miri
with zero ignored.  SLUB debug and release each pass **250 tests**, and
the staged workspace gate passes **1,862 tests** across 349 targets
(`workspace-explicit-cpu-gate.log.gz`).  SMP, reclaim, slub-init, and
offline differentials pass.  Payload build/`xtask verify` and the
pinned-QEMU matrix pass **20/20**; the image SHA-256 is
`442b289b11c16d1b212ac341a1ae2918f185684e36295571c44f3fe5a7720ec9`.
See `debug-explicit-cpu.log.gz`, `release-explicit-cpu.log.gz`,
`slub-clippy-explicit-cpu.log.gz`, `payload-build-explicit-cpu.log.gz`,
`payload-verify-explicit-cpu.log.gz`, `matrix-explicit-cpu-q1114.log.gz`,
and `matrix-explicit-cpu-q1114-logs.tar.gz`.

The full six-target SLUB Miri pool for revision `013c263` passed **93/93**
with zero ignored (`explicit-cpu-complete-summary.txt`,
`explicit-cpu-complete-results.json`, and
`explicit-cpu-complete-logs.tar.gz`).  Parallel scheduler execution, sheaf
allocator ownership, runtime refcount RMW transitions, other non-pair
record fields, and CPU hotplug remain open; `smp` stays **recheck**.

## Explicit-CPU delivery ownership — 2026-12-27

`run_deferred_work_on_cpu` and `SharedSlub::run_deferred_work_on_cpu` now
drain through the same explicit-CPU context as the defer entry points.
A drop guard owns the exclusive `SlubState` borrow, reborrows it for the
existing drain operation, and restores the previous CPU on success, error,
and unwind.  Existing current-CPU wrappers delegate to this path, so the
new operation is used by production callers rather than only by tests.
The shared state/model lock remains serialized; this is not a parallel
scheduler or a CPU-migration implementation.

The success regression starts with `current_cpu = 1` and work on CPU 0,
then verifies that CPU 0 is drained and CPU 1 is restored.  A failed
unknown-object delivery verifies that the entry remains queued, irq_work
is re-armed, and both IRQ and CPU state are restored.  Invalid CPUs fail
with `CpuOutOfRange` without changing context.  See `defer_tests.rs` and
the complete Miri artifacts below.

The defer suite passes **31 tests** natively.  SLUB debug and release each
pass **252 tests**, and the staged workspace gate passes **1,864 tests**
across 349 targets (`workspace-explicit-delivery-gate.log.gz`).  SMP,
reclaim, slub-init, and offline differentials pass.  Payload build and
`xtask verify` pass; the pinned-QEMU matrix passes **20/20**.  `reg512`
required the harness's bounded second PIT-calibration attempt, and every
boot reached the model.  The image SHA-256 is
`b1198ca0a2cc7b6fcaf081cafe8727a35f989f312bdbfe198d9d19e21dd59eff`.
See `debug-explicit-delivery.log.gz`, `release-explicit-delivery.log.gz`,
`slub-clippy-explicit-delivery.log.gz`,
`payload-build-explicit-delivery.log.gz`,
`payload-verify-explicit-delivery.log.gz`,
`matrix-explicit-delivery-q1114.log.gz`, and
`matrix-explicit-delivery-q1114-logs.tar.gz`.

The complete six-target Miri pool for this revision passed **95/95** with
zero ignored (`explicit-delivery-complete-summary.txt`,
`explicit-delivery-complete-results.json`, and
`explicit-delivery-complete-logs.tar.gz`).  Parallel scheduler execution,
sheaf allocator ownership, runtime refcount RMW transitions, other
non-pair record fields, and CPU hotplug remain open; `smp` stays
**recheck**.

## Shared explicit-CPU RCU producers — 2026-12-27

`SharedSlub` now uses a reader/writer lock.  Whole-state/model mutation and
 deferred delivery use the write guard; explicit-CPU RCU-sheaf defer and
per-CPU queue/IRQ observations use the read guard.  `DeferredWork`'s own
lock protects queue state, and `IrqWork` remains atomic.  Object defer and
whole-state delivery stay serialized; this is not a complete SMP scheduler.

The distinguishing stress case starts four threads on four CPUs, with each
thread queuing eight sheaves through the explicit production entry point.
The regression checks that all 32 entries are retained exactly once and that
each target queue has irq_work armed.  It is a race/atomicity regression,
not a throughput or parallel-speedup proof.  See `defer_tests.rs` and the
focused Miri result when complete.

The defer suite passes **32 tests** natively.  SLUB debug and release each
pass **253 tests**, and the staged workspace gate passes **1,865 tests**
across 349 targets (`workspace-shared-rwlock-gate.log.gz`).  SMP, reclaim,
slub-init, and offline differentials pass.  Payload build and `xtask verify`
pass; the pinned-QEMU matrix passes **20/20**, with every boot reaching the
model on the first attempt.  The image SHA-256 is
`6b594869352d5e97eba395708d014fe61d462f4a7e0736c93648fe67c87c8afa`.
See `debug-shared-rwlock.log.gz`, `release-shared-rwlock.log.gz`,
`slub-clippy-shared-rwlock.log.gz`,
`payload-build-shared-rwlock.log.gz`, `payload-verify-shared-rwlock.log.gz`,
`matrix-shared-rwlock-q1114.log.gz`, and
`matrix-shared-rwlock-q1114-logs.tar.gz`.

The isolated four-CPU producer regression passes **1/1** under Miri
(`shared-rwlock-producer-miri.log.gz`).  The complete six-target pool for
this revision passed **96/96** with zero ignored
(`shared-rwlock-complete-summary.txt`,
`shared-rwlock-complete-results.json`, and
`shared-rwlock-complete-logs.tar.gz`).  Parallel scheduler execution, sheaf
allocator ownership, runtime refcount RMW transitions, other non-pair
record fields, and CPU hotplug remain open; `smp` stays **recheck**.

## Atomic object producers and CPU defaults — 2026-12-27

`CpuState::preempt_depth` is now an `AtomicU32` with relaxed CAS updates
that preserve saturating increment/decrement behavior.  Explicit object
defer uses the read guard, so object and RCU-sheaf producers can share
per-CPU queue ownership while whole-state delivery remains exclusive.
`CpuState::default()` continues to mean interrupts disabled, distinct from
`CpuState::new()` with interrupts enabled; a dedicated regression covers
that distinction.

The four-CPU object-producer regression checks queue retention, irq_work
arming, and zero restored preemption depth for every target CPU.  The defer
suite passes **33 tests** natively and the lock suite passes **6 tests**.
SLUB debug and release each pass **255 tests**, and the staged workspace
gate passes **1,867 tests** across 349 targets
(`workspace-atomic-default-gate.log.gz`).  SMP, reclaim, slub-init, and
offline differentials pass.  Payload build and `xtask verify` pass; the
pinned-QEMU matrix passes **20/20**, with every boot reaching the model on
the first attempt.  The image SHA-256 is
`fd409fc188d4df745d73b4e517e9593212fd33c964213d97ce7b3ef6c4c0d9c2`.
See `debug-atomic-default.log.gz`, `release-atomic-default.log.gz`,
`slub-clippy-atomic-default.log.gz`,
`payload-build-atomic-default.log.gz`, `payload-verify-atomic-default.log.gz`,
`matrix-atomic-default-q1114.log.gz`, and
`matrix-atomic-default-q1114-logs.tar.gz`.

The complete six-target Miri pool for this revision passed **98/98** with
zero ignored (`atomic-default-complete-summary.txt`,
`atomic-default-complete-results.json`, and
`atomic-default-complete-logs.tar.gz`).  Parallel scheduler execution,
sheaf allocator ownership, runtime refcount RMW transitions, other
non-pair record fields, and CPU hotplug remain open; `smp` stays
**recheck**.

## Current-CPU read-guarded producers — 2026-12-27

`SharedSlub` current-CPU defer and pending readers now use the read guard
as well as the explicit-CPU entry points.  The guard excludes whole-state
mutation for the entire operation, so reading `current_cpu` through a
shared state borrow does not require an atomic representation or a second
lock.  Delivery still takes the write guard and remains serialized.
The shared producer/delivery regression now exercises this ownership
path rather than claiming that all production is serialized.

The defer suite passes **33 tests** natively.  SLUB debug and release each
pass **255 tests**, and the staged workspace gate passes **1,867 tests**
across 349 targets (`workspace-current-read-guard-gate.log.gz`).  SMP,
reclaim, slub-init, and offline differentials pass.  Payload build and
`xtask verify` pass; the image SHA-256 is
`663d19abac6178b91786821629b69631c89e5434d57fe6b865e6918d0520e1c9`.
See `debug-current-read-guard.log.gz`, `release-current-read-guard.log.gz`,
`slub-clippy-current-read-guard.log.gz`,
`payload-build-current-read-guard.log.gz`, and
`payload-verify-current-read-guard.log.gz`.

The first matrix attempt failed **18/20** because the flag-512 boot was
truncated before its SMP and Memory lines (`matrix-current-read-guard-failed-q1114.log.gz` and
`matrix-current-read-guard-failed-q1114-logs.tar.gz`).  An identical-image
single-boot retry contained those lines and passed both failed checks.  The
fresh full matrix then passed **20/20** (`matrix-current-read-guard-retry-q1114.log.gz` and
`matrix-current-read-guard-retry-q1114-logs.tar.gz`), with every boot
reaching the model on the first attempt.  The complete six-target Miri pool
for this revision passed **98/98** with zero ignored
(`current-read-guard-complete-summary.txt`,
`current-read-guard-complete-results.json`, and
`current-read-guard-complete-logs.tar.gz`).  Parallel scheduler execution,
sheaf allocator ownership, runtime refcount RMW transitions, other
non-pair record fields, and CPU hotplug remain open; `smp` stays
**recheck**.

## Shared deferred delivery with per-entry lock release — 2026-12-27

`SharedSlub` delivery now detaches owned batches under the read guard and
performs each state/model mutation under the write guard for one entry,
releasing it between entries so producers can enqueue.  The target CPU is
resolved and delivery is elected in the same read-guard scope; the global
`current_cpu` is never changed.  `DeliveryCleanup` restores IRQ state and
finishes or re-arms delivery on success, error, and unwind.  It drops the
read guard before requesting the write guard, preserving the pinned
operation order without a reader/writer wait cycle.  Existing wrappers use
this path, and object/sheaf operations are shared production helpers.

The defer suite passes **33 tests** natively.  SLUB debug and release each
pass **255 tests**, and the staged workspace gate passes **1,867 tests**
across 349 targets (`workspace-shared-delivery-v3-gate.log.gz`).  SMP,
reclaim, slub-init, and offline differentials pass.  Payload build and
`xtask verify` pass; the image SHA-256 is
`8db67c55c0e30afff6f34912f7c20c61a9d682cf0fcc9a8b39714da19708a694`.
See `debug-shared-delivery-v3.log.gz`, `release-shared-delivery-v3.log.gz`,
`slub-clippy-shared-delivery-v3.log.gz`,
`payload-build-shared-delivery-v3.log.gz`, and
`payload-verify-shared-delivery-v3.log.gz`.

The pinned-QEMU matrix passed **20/20**; `flag512` required the harness's
bounded second PIT-calibration attempt, and every boot reached the model
(`matrix-shared-delivery-v3-q1114.log.gz` and
`matrix-shared-delivery-v3-q1114-logs.tar.gz`).  The complete six-target
Miri pool for this revision passed **98/98** with zero ignored
(`shared-delivery-v3-complete-summary.txt`,
`shared-delivery-v3-complete-results.json`, and
`shared-delivery-v3-complete-logs.tar.gz`).  Parallel scheduler execution,
sheaf allocator ownership, runtime refcount RMW transitions, other
non-pair record fields, and CPU hotplug remain open; `smp` stays
**recheck**.

## Partial bulk collection lock scope — 2026-12-27

The pin acquires `n->list_lock` before the `get_partial_node_bulk` scan,
clears each visited slab's partial state, moves the collected prefix, and
restores the lock and IRQ state.  The Rust implementation previously cleared
`SL_partial` before the inner bulk move acquired that lock.  A held-lock
regression therefore returned `LocalLockContended` after changing the flag;
the failing trace is `partial-bulk-contention-before.log.gz`.

`get_partial_node_bulk_with_flags` and `__refill_objects_node_with_flags`
now implement the pin's blocking/trylock choice.  The scan is read-only under
one node-lock hold; prefix and destination validation precedes the flag and
link mutations.  The empty-partial early return leaves the caller's context
untouched, and the counter scan uses one atomic snapshot with the pin's
wrapping unsigned arithmetic.  The empty-context failing trace is
`partial-bulk-empty-before.log.gz`; the fixed targeted and full sheaf logs are
`partial-bulk-after.log.gz` and `sheaf-partial-bulk-final.log.gz`.

The frozen source passes **24 sheaf tests**, **258 SLUB tests in each of
debug and release**, and **1,870 workspace tests** across 349 targets
(`workspace-partial-bulk-final-gate.log.gz`).  SMP, reclaim, slub-init, and
offline differentials pass.  Payload build and `xtask verify` pass with image
SHA-256 `baba81c3484b86191f0d8d0b18fdc3deb3a44cca9c55735b5aaad3d500de558e`.
The ordinary payload refill wrapper retains the pin's blocking mode; the
no-spin caller in remote-node `__refill_objects_any` remains unintegrated in
the single-node model.  Blocking contention is still the existing serialized
model, not a live SMP wait.  The pinned-QEMU matrix passed **20/20**;
`flag256` used the harness's bounded second attempt, and every boot reached
the model (`matrix-partial-bulk-final-q1114.log.gz`,
`matrix-partial-bulk-final-q1114-logs.tar.gz`, and
`qemu-partial-bulk-final-q1114-logs.tar.gz`).  The final six-target Miri pool
passed **101/101** with zero ignored (`partial-bulk-final-pool-summary.txt`,
`partial-bulk-final-pool-results.json`, `partial-bulk-final-pool-logs.tar.gz`,
and `partial-bulk-final-pool.log.gz`).  Earlier server-restart cancellations
are recorded in `miri-partial-bulk-cancelled.txt` and are not counted as
passes.  Real parallel scheduler execution, sheaf ownership, runtime
refcount RMW, other non-pair fields, and hotplug remain open; `smp` stays
**recheck**.

## Per-CPU delivery ownership handoff — 2026-12-28

A reclaim during an active `deferred_percpu_work` callback could previously
elect a second consumer: `DeferredWork::begin_delivery` delegated directly to
`IrqWork::begin`, whose pending-bit transition does not exclude an already
active owner.  Shared cleanup also finished that owner before restoring the
CPU's IRQ state, allowing a stale restoration to overlap the next delivery.
The failing regression is `delivery-election-before.log.gz`.

`DeferredWork` now protects an active-delivery bit with its queue lock.  A
reclaim cannot elect another consumer until the owner finishes.  Completion
is split into `finish_irq_work` (the pin's BUSY transition), IRQ restoration,
and `release_delivery`; both the direct drain and `SharedSlub::DeliveryCleanup`
use that handoff, so the owner survives until IRQ restoration is complete.
The fixed targeted and full defer logs are `delivery-election-after.log.gz`
and `defer-delivery-owner.log.gz`.

The frozen source passes **35 defer tests**, **260 SLUB tests in each of
debug and release**, and **1,872 workspace tests** across 349 targets
(`workspace-delivery-owner-gate.log.gz`).  SMP, reclaim, slub-init, and offline
differentials pass.  Payload build and `xtask verify` pass with image SHA-256
`cdac54821dbfeba24e317938a0d64ce2b2653bcde4e74f0c0f1f58e434f8b178`.
The pinned-QEMU matrix passed **20/20**; `reg512` used the harness's bounded
second attempt, and every boot reached the model (`matrix-delivery-owner-q1114.log.gz`,
`matrix-delivery-owner-q1114-logs.tar.gz`, and
`qemu-delivery-owner-q1114-logs.tar.gz`).  The final six-target Miri pool
passed **103/103** with zero ignored (`delivery-owner-pool-summary.txt`,
`delivery-owner-pool-results.json`, `delivery-owner-pool-logs.tar.gz`, and
`delivery-owner-pool.log.gz`).  Earlier payload/Miri artifacts for superseded
snapshots are not claimed here.  Real parallel scheduler execution, sheaf
ownership, runtime refcount RMW, other non-pair fields, and hotplug remain
open; `smp` stays **recheck**.

## Empty-slab discard ordering — 2026-12-28

The pin's `__slab_free` empty-slab branch unlocks `n->list_lock` before
`discard_slab` and `dec_slabs_node`.  Rust previously decremented the node
counters before `unlock_irqrestore`.  A disposable instrumented `sh8_free_core`
probe failed on that ordering (`slab-free-order-before.log.gz`) and passed
after the decrement was moved to the post-unlock discard position
(`slab-free-order-after.log.gz`); see `slab-free-order-probe.md` for the exact
scratch-only observation and commands.

The production change preserves list removal, IRQ restoration, and deferred
free ordering.  The frozen source passes **24 sheaf tests**, **260 SLUB tests
in each of debug and release**, and **1,872 workspace tests** across 349
targets (`workspace-discard-order-gate.log.gz`).  SMP, reclaim, slub-init, and
offline differentials pass.  Payload build and `xtask verify` pass with image
SHA-256 `ec91d5789fbe5eb77f6f460f90f6828dd4deddcc3d82b3d8593443edc297c4b9`.
The pinned-QEMU matrix passed **20/20**; `reg2048` used the harness's bounded
second attempt, and every boot reached the model (`matrix-discard-order-q1114.log.gz`,
`matrix-discard-order-q1114-logs.tar.gz`, and
`qemu-discard-order-q1114-logs.tar.gz`).  The final six-target Miri pool was
bounded by SIGTERM after an extended run; see `discard-order-miri-timeout.txt`,
`discard-order-miri-timeout-logs.tar.gz`, and
`discard-order-miri-timeout-runner.log.gz`.  The focused `sh8_free_core` Miri
regression passed **1/1 in 67.81s** (`discard-order-sh8-miri.log.gz`), but the
full-pool coverage remains unverified, not a pass or failure.  Real parallel
scheduler execution, sheaf ownership, runtime refcount RMW, other non-pair
fields, and hotplug remain open; `smp` stays **recheck**.

## Per-CPU atomic IRQ ownership — 2026-12-28

`CpuState::interrupts_enabled` is now an atomic word with sequential-
consistency ordering.  Serialized callers use the `&mut self` setter;
only the elected delivery owner uses the crate-private atomic replace and
restore operations.  `SharedSlub` restores IRQ state and releases the active
delivery owner in one read-guard scope, while whole-state/model mutation
remains write-guarded.  `SharedSlub::interrupts_enabled_on_cpu` provides a
safe per-CPU observation without exposing a mutable reference.

The distinguishing case is explicit delivery on one CPU while a producer or
observer on another CPU accesses the shared owner: the IRQ word remains
per-CPU and the global `current_cpu` is not changed.  The existing explicit
CPU delivery regression now checks both CPUs' saved IRQ states and invalid
CPU handling.  The frozen source passes **35 defer tests**, **260 SLUB tests
in each of debug and release**, and **1,872 workspace tests** across 349
targets (`workspace-atomic-irq-v2-gate.log.gz`).  SMP, reclaim, slub-init,
and offline differentials pass.  Payload build and `xtask verify` pass with
image SHA-256 `24df746f335b6d5b1bc282290ba5c3617062d18e30d2afcd40fc97433a0d4c37`.
The pinned-QEMU matrix passed **20/20**; `reg2048` used the harness's bounded
second attempt, and every boot reached the model (`matrix-atomic-irq-v2-q1114.log.gz`,
`matrix-atomic-irq-v2-q1114-logs.tar.gz`, and
`qemu-atomic-irq-v2-q1114-logs.tar.gz`).  The final six-target Miri pool is
still running; earlier payload/Miri artifacts for superseded snapshots are not
claimed here.  Real parallel scheduler execution, sheaf ownership, runtime
refcount RMW, other non-pair fields, and hotplug remain open; `smp` stays
**recheck**.

## Review of a817e93

The `smp`, `offline` and downstream rows remain in recheck.
[Raw results](review-a817e93.tar.gz) include scratch probes and failing logs
under `fx-review/before-*`. Append each probe to the corresponding integration
test in a disposable copy of a817e93 and select `review_`. Use Miri with
`-Zmiri-preemption-rate=0.1` for the pair probe.

- A shared sheaf owner could lose its object and lock to a serialized flush.
  The original release then failed. Each non-copyable `CpuLock` now carries
  its own owner cell. Exclusive access protects serialized entry and shared
  callers compete by CAS. Sheaf, node and barn tests check both directions.
  Flush retains the object on contention and drains it after release.
- Two loads returned (0, 1) while the writer published only equal words.
  Private pair fields and a zero-to-zero CAS give snapshots the same width
  and synchronization as updates. A mismatch supplies both observed words.
  The record path retains the live-head check and existing alignment invariant.
  The threaded test uses separate pair storage. Miri exercises the locked
  fallback. Native tests cover the runtime-selected path. Ordinary record
  readers still require serialized access.
- Starting at CPUHP_SLUB_DEAD skipped teardown and returned success. The
  pinned C walk selects step 10, exposes 9 during teardown and restores
  state and target to 10 on failure (-11). See `cpuhp.log` and the Rust
  starting-state regression. Live hotplug and full rollback remain open.
- Install `ignored.rs` as the scratch SLUB test `review_ignored.rs` and run
  the parallel runner with that target. The child exits zero with one ignored
  test. The old runner passed. The updated runner fails. See `negative/`
  and `runner-tests.log` for the fixture and ten runner checks.

[Workspace run](workspace-review-a817e93.log.gz) passed 1,849 tests. SLUB
passed 241 tests in each profile, formatting and Clippy with warnings denied.
The SMP, offline, reclaim and slub-init oracle scripts passed. The
`smp-review-20261227a` build passed xtask verification and all 20 QEMU checks.
All eight boots reached the model on their first attempt. The archive includes
the matrix output and build log. Build warning counts match the prior build.
Boot checks cannot establish concurrent execution or IRQ exclusion.

The six complete Miri targets passed 84/84 with zero ignored. The runner
recorded 1,128.417 seconds for sheaf_tests, the longest target. Existing
integer-to-pointer warnings remain. The default gate ignores leaks.

```sh
python3 tools/tests/run_miri.py -p slub -t sheaf_tests -t defer_tests \
  -t flush_tests -t freelist_atomic_tests -t smp_ownership_tests -t lock_tests \
  --log-dir /tmp/fx-review/miri
```

## Previous recheck — optimistic refill return and conflict fallback

The `smp` row remains **`recheck`**. This increment replaces the direct
`__slab_try_return_freelist` writes with the pinned one-attempt operation:
the wrapper reads the old pair, the reusable snapshot core takes
`n->list_lock`, performs one freelist CAS, and adds the slab to the partial
TAIL only after success. A stale pair returns `false` without changing the
pair or list, and every exit restores the saved IRQ/preemption state.
`free_refill_remainder` now implements the pinned fallback by walking the
remaining head-first chain, reversing it into `DetachedFreelist` take order,
and transferring it to `__slab_free` instead of dropping leftover objects.
`pair_snapshot_mut` also checks slab membership before reading the record.

The regressions cover a stale-pair conflict with unchanged pair/list state,
zero-count rejection, exact restoration of all 62 detached links, and lock/IRQ
balance. The exact-source SLUB suite (21 sheaf tests), **1,845 workspace
tests**, release tests, Clippy, and the SMP/offline/reclaim/init
differentials pass. The `smp-try-return-20261226a` payload passed `xtask
verify` and its QEMU 11.1.4 matrix passed **20/20**, all boots reaching the
model; image SHA-256
`1abeb616640ce5b9a858a8d0d6c76e7fb3890a1557719738cc2f606ad6940b20`.
Raw artifacts are in this directory. Real SMP scheduling, IRQ interleaving,
read-side atomic conversion for every record reader, and CPU-hotplug execution
remain open. The stale-snapshot regression is a deterministic conflict model,
not a threaded SMP proof; the boot matrix does not close these gaps.

### Final verification on base 29638f4

The full four-target run in `miri-full-20261227.tar.gz` under
`ferrinux-miri-oc-complete` passed 51/51 with the refill changes.
The first workspace rerun is in `workspace-refill-29638f4.log.gz`.
The fallback test originally checked objects 2 through 62 and missed the
terminal link. Extending the range through 63 checks the final -1 directly.
Only this assertion changed after the full Miri run. From rust/ the focused
rerun passed with the existing integer-to-pointer warnings.

```sh
MIRIFLAGS=-Zmiri-ignore-leaks cargo +nightly miri test --locked -p slub --test sheaf_tests -- --exact free_refill_remainder_restores_detached_chain
```

The `*-refill-tail-29638f4.log.gz` logs cover the focused Miri run,
1,845 workspace tests and 237 release SLUB tests. Format and Clippy passed.
The existing matrix covers the unchanged payload. The conflict and fallback
tests exercise separate transitions. A concurrent reader of the live record
during a conflicting refill remains unverified.

## Previous increment — atomic freelist and SMP ownership model

The `smp` row remains **`recheck`**. This increment adds:

- `FreelistCounters` and `update_freelist_pair`, using `lock cmpxchg16b` on
  x86-64 with a locked atomic fallback for Miri/other targets. Record-backed
  access uses `AtomicU64::from_mut`, not an unsafe record-to-atomic cast.
- Retry loops in `__slab_free` and partial-node allocation that rebuild the
  tail link and counters from each conflict snapshot. Node-list locking uses
  caller-held variants, and every error path releases an acquired lock.
- `SharedOwner` atomic ownership cells for sheaf, node-list, and barn locks,
  plus owner-aware `SlubState::migrate_to`/`with_cpu` transitions and
  restoration-error retention.

The regressions cover real-thread CAS contention and retry, record-level
conflict snapshots, owner acquisition and wrong-owner release, locked-CPU
migration, dual failure, trylock decline, and lock/IRQ balance. All 24 flush
tests, 23 deferred-work tests, three ownership tests, and three atomic-pair
tests pass, along with SMP/offline/reclaim/init differentials, workspace and
release tests, Clippy, and Miri. The `smp-atomic-final-20261226a` payload
passed `xtask verify` and its QEMU 11.1.4 matrix passed **20/20**, all boots
reaching the model; image SHA-256
`847ce74e8c77535c794efc4488564bd9ab45dc08a5b689813fe3e2aa34fd3a64`.
Raw artifacts are in this directory. Real SMP scheduling, IRQ interleaving,
read-side atomic conversion for every record reader, and CPU-hotplug execution
remain open; the boot matrix does not close these gaps.

## Historical locking record

Part of the `smp` obligation (dependency register). This record
covers the locking disciplines: IRQ exclusion around node list
operations, the sheaf-lock trylock/blocking split, lock ordering
and the atomic retry loops — closed by the differential acceptance
below (CPU *hotplug execution* remains a live code path with
[`offline`](../../inventory/dependency-tracking.md); this row's
migration gate — per-cpu sheaf/lock identity — is exercised).

## Upstream branches audited (pin v7.3.9)

- `__slab_free` (mm/slub.c:5801-5905): the cmpxchg loop
  (:5817-5855) speculatively acquires `spin_lock_irqsave(&n->list_lock)`
  (:5850) when the free can change list membership; a single
  unlock covers `add_partial(n, slab, ADD_TO_TAIL)` (:5886,
  :5889), the no-manipulation early return (:5869-5872) and the
  `slab_empty` path (`remove_partial` :5898, unlock :5902,
  `discard_slab` :5904).
- `pcs_flush_all` (:3048-3073): `local_lock` only around the
  spare/rcu_free detach; unlock at :3063; the spare flush/free,
  the `call_rcu` handoff and `sheaf_flush_main` run UNLOCKED.
- The sheaf fast paths use `local_trylock` and decline:
  `free_to_pcs` :4850/:4794, `alloc_from_pcs` :5225-; the
  blocking `local_lock` appears only in the flush/defer sites
  (:2951, :3053, :4140, :5225, :5288).
- `__pcs_replace_full_main` (:5971-6089): the sheaf lock is
  DROPPED around the `alloc_empty:` leg (label :6042, unlock
  :6043 — the pin has NO `SLAB_ALLOC_NO_RECURSE` gate on
  `alloc_from_pcs`'s main-pop :4833-4883, so a self-charging
  cache's nested alloc runs the FAST path and pops this cache's
  main), around the -E2BIG spare flush (:6027) and around the
  main try-flush (:6061 — `__sheaf_flush_main_batch` unlocks
  :2937 around the bulk free and the route returns UNLOCKED).
  Every leg RE-ACQUIRES via `local_trylock` (:6064, :6080) with
  the pin's decline legs (barn_put_empty_sheaf + NULL), and the
  bootstrap/barn-NULL back-offs unlock before returning NULL
  (:5984, :5990) — NULL return means NO re-unlock by the
  caller. The lock window is outcome-live, not inert.

## Model state (Rust)

- `crate::lock::CpuLock` + `SlubState::sheaf_locks` implement the
  per-(cache,cpu) `local_lock` family with real preemption-depth
  and IRQ save/restore accounting — the pin's lock is a member of
  the per-cpu `struct slub_percpu_sheaves` (mm/slub.c:448-453)
  and every `local_*` macro resolves the CURRENT cpu, so
  `sheaf_locks: [[CpuLock; NR_POSSIBLE_CPUS]; CACHE_CAP]`,
  `cpus: [CpuState; NR_POSSIBLE_CPUS]` and `current_cpu`
  (sheaf.rs:868-876) carry the identity; the lock methods
  (sheaf.rs:959-995) resolve `(cache_id, current_cpu)` exactly as
  the pin's `this_cpu_ptr` does. `NodeLists` carries `list_lock`
  with `lock_irqsave`/`unlock_irqrestore` around every partial
  operation.
- Production callers: `free_to_pcs`/`__free_to_pcs_batch`
  (free.rs) decline on contention; `alloc_from_pcs`/
  `alloc_from_pcs_bulk` decline and back off through `barn_put`;
  `sheaf_try_flush_main` implements the do/while retry loop
  (`ret` set after the trylock — the empty-sheaf `true`
  contract); `pcs_flush_all` matches the upstream detach-under-
  lock / flush-unlocked split.
- `__pcs_replace_full_main` (free.rs:313-449, fixed at 9db313b
  after the bs37 differential) models the pin's lock contract:
  `Ok(None)` = the sheaf lock is RELEASED (the pin's free_to_pcs
  callers never re-unlock a NULL return), `Ok(Some)` = held,
  `Err` = the caller unwinds; the alloc_empty/flush legs run
  UNLOCKED and re-acquire via trylock with the pin's decline
  legs (barn_put_empty + NULL). `free_to_pcs` (free.rs:195-225)
  entry-trylocks and every free_tests caller asserts the
  contract.
- Lock order: the sheaf lock is never taken under `list_lock`
  (the `NodeLists` helpers lock fully internally, so no caller
  window exists from which the inversion could run); nested
  sheaf→list acquisition happens in the alloc slow path refills
  (upstream order). Section-window difference recorded: upstream
  holds `list_lock` across the whole `__slab_free` section, the
  model per list operation — externally equal single-threaded
  ([locking audit](../../inventory/slub-locking-audit.md)).
- The cmpxchg retry loop is first-iteration-only single-threaded
  (recorded); the trylock retry loops are live and declined by
  tests.

## Tests

- `rust/mm/slub/tests/lock_tests.rs`: primitives (contention,
  preemption depth, irqsave restore-when-off, unlock discipline,
  nesting).
- `free_tests`: `sf11` (free fast-path decline), `sf12`
  (bulk-alloc and try-flush decline + the retry loop), and the
  two caller-level list-lock pins:
  - `smp_slab_free_add_partial_balances_list_lock_and_irq` —
    the `kmem_cache_free` pfmemalloc slow path on a full slab
    lands it at the partial TAIL (upstream :5886) and closes the
    IRQ-exclusion window: list lock released, saved interrupt
    state restored, sheaf trylock balanced, preempt depth back
    to 0.
  - `smp_add_partial_overflow_via_caller_keeps_locks_balanced` —
    the model-only CAP=64 boundary (upstream list is unbounded)
    fails loud through the same caller with the list unmutated
    and both locks balanced (the merge-before-list order matches
    :5828-before-:5886).
- `sheaf_tests`, `slab_tests` (`nl1`), `defer_tests`: the other
  lock-discipline pins listed in the audit rows.
- The closure corpus (below): `tools/oracle/smp/scenarios.txt`
  drives the mirror `rust/mm/slub/tests/slub_init_oracle_dump.rs`
  (generic-corpus mode) and the C oracle identically; the P/U
  (lock pre-hold/release) and T (current-cpu switch) records
  exercise decline and migration on both sides.

Gates: 187 `slub` (23 suites) + 1732 workspace tests, `clippy -p
slub --all-targets` clean, host + payload checks green
(2026-12-24).

## Historical acceptance smp (superseded)

Reference d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5
Revision 0151786f42719ed55057c271564947b28a6f693a
Command tools/oracle/smp/run.sh
Log docs/evidence/smp-locking/verify-smp-closure.log
Historical result only; current recheck gaps are listed above.

Upstream mm/slub.c:5971-6089 __pcs_replace_full_main
Implementation rust/mm/slub/src/free.rs:313-432 __pcs_replace_full_main
Consumer rust/mm/slub/src/free.rs:195-225 free_to_pcs

Configuration the smp corpus (tools/oracle/smp/scenarios.txt,
7 scenarios, 7 distinct internal states) drives BOTH sides
unchanged: the frozen pin fragments compiled from the reference
tree (generate_oracle.py) with the harness main's REAL locks
(the C1 local_trylock/spinlock with the IRQ mirror and the
discipline witnesses — acquires, DECLINES, irq_windows,
acq:<class> and nest-pair counters, all in the log's stderr
block per scenario) and the Rust production mirror with
per-(cache,cpu) sheaf locks and the T-switchable current cpu.

IRQ exclusion: the oracle's local_trylock_irqsave/unlock_
irqrestore windows run with the real h_irqs_on mirror (226-235
irq windows per scenario counted); the Rust CpuLock carries the
same save/restore accounting; the S dumps and observations match.

Lock order: declined frees run `__slab_free` list surgery UNDER
the held sheaf lock — the sheaf<-list nesting witnesses (x1/x2/
x5 per scenario); the self-charging install legs witness
sheaf<-barn (acq:barn + the nesting pair) — upstream order, no
inversion on either side.

CPU migration: the T record switches the current cpu; cpu2's
per-cpu pcs and locks then serve allocs/frees while cpu0's
slots sit idle (smp-migrate; the S per-slot records diverge per
cpu and agree C vs Rust), and smp-migrate-decline holds cpu0's
lock (2 declines) while the MIGRATED cpu allocates on its own
UNaffected lock — the per-(cache,cpu) identity of
mm/slub.c:448-453 + this_cpu_ptr, the C3 model leg.

Atomic retries: the P pre-hold makes the frozen trylock fast
paths DECLINE allocs, single frees and the bulk pair exactly as
under contention — the slow-path service route with the sheaf
untouched (smp-decl-*; the decline counters 2/2/2 in the log).

Counterexample (production bug found by this corpus): the
self-charging kmalloc-256 install pair (smp-charge-install =
bs37, smp-charge-barn = bs60). A capacity-28 sheaf is 256 bytes,
so kmalloc-256's own sheaf charging RE-ENTERS alloc_from_pcs of
the SAME cache with no NO_RECURSE gate on the main-pop
(:4833-4883); the pin unlocks at alloc_empty: (:6043) so the
nested alloc POPS main (28→27, install branch 2), while the
pre-fix mirror kept the lock, DECLINED to the slow path and took
install branch 4 — the whole S record diverged. Fix 9db313b
(free.rs:313-449, contract above); the legs agree byte-for-byte
after.

Failure the P-hold declines route through the pin's failure
legs: the got_empty trylock decline returns the empty sheaf to
the barn (`barn_put_empty_sheaf`) and the operation continues
via `__slab_free`/slow path with the sheaf untouched; the oracle
asserts per-scenario object conservation and a balanced lock/IRQ
witness state (acquires − releases, no held lock at scenario
end) and the mirror's `Err`/`Ok(None)` contract legs unwind with
the lock RELEASED (11 free_tests call sites assert the entry
trylock + contract; no panic, no leaked object, no error
surface visible to callers — declines are internal).

Constants no new production constants: `NR_POSSIBLE_CPUS` and
`CACHE_CAP` are pre-existing (the harness's `nr_cpu_ids` = 4
matches the model array); the fixture geometry (order-0 seed
pfns 3200-3260, kmalloc-256's 28-slot sheaf =
`SLAB_SHEAF_OBJECTS_OFFSET` + 28·8 = 256 bytes self-charging,
`T 2`) is cross-checked against the pin's `sheaf_capacity`
computation and `calculate_slab_order`.

Internal both sides emit the identical record stream (S per-cpu
sheaf/barn states, O alloc/free identities, P/U/T op echoes) —
byte-identical cmp — and the JSONL internal.path per scenario is
distinct across all 7 scenarios.

External every kmem_cache_alloc/kfree/bulk object identity
matches C vs Rust, including the declined-route slow-path
objects and the split-cpu frees.

Result the row's gate — real IRQ exclusion, lock ordering, CPU
migration and atomic retries — exercised through live
production callers on BOTH sides (the frozen pin fragments
themselves, not a reimplementation); register `smp` flips
work→closed, unblocking `offline`, `workers` and `grace`; 23
`slub` suites + 1732 workspace tests, clippy, host + payload
checks and the boot matrix green at the verified revision.

Boot matrix `smp-closure` (image 622f4c33, xtask verify ok):
20/20 checks reached-model sentinel-complete —
matrix-smp-closure-attempts.txt + matrix-smp-closure.log
(flag2048 retryable TSC pit-fail flake on attempt 1, witness
preserved in the qemu-logs tree).

## Open

- Real multi-CPU EXECUTION: hotplug teardown
  (`__pcs_flush_all_cpu` under `slub_cpu_dead`, the `offline`
  row), irq_work delivery (`irq`), per-CPU workers
  (`workers`) and grace quiescence (`grace`) — these consume the
  per-cpu identity and lock contracts this row closed.

Follow-up leg: the `barn->lock` spinlock with the `allow_spin`
lock/trylock split and the atomic DECLINE
([barn-smp-lock](../barn-smp-lock/README.md), incl. the
`slub_cpu_dead` walk in [offline-cpuhp](../offline-cpuhp/README.md)).
