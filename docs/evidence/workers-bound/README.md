# Bound deferred-vfree per-CPU state (workers, partial)

Reference: Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` (v7.3.9).
Implementation commit: `9b9182efc67ad28f22174e053c3639e3c77b56a1`.
Verified differential revision: `9b9182efc67ad28f22174e053c3639e3c77b56a1`.
This is not an acceptance record for `workers` or `flush`.

## Prediction and mismatch

Upstream `delayed_vfree_work` (mm/vmalloc.c:3408-3415) recovers the
per-CPU `vfree_deferred` from its embedded work item, removes the whole
llist, and calls `vfree` for each node newest-first. `vfree_atomic`
(3424-3439) schedules that work only when the first node is added.

The payload previously stored a sentinel which halted if the callback
fired, and `VfreeDeferredState` owned a separate per-CPU array rather than
the mapped array used by the payload. The distinguishing input is two areas
queued on CPU 0 with the worker paused: Linux predicts one pending work item
and no released areas until `flush_work`, then both areas are released
newest-first and the work is clear. The sentinel predicts a halt; using the
owned array predicts draining a different list.

## Implementation

- `VfreeDeferredState` can bind an externally owned, stationary per-CPU
  array. All list, work, and observation operations use the bound array;
  the owned array remains the host-fixture default.
- Rebinding rejects initialized state with pending work or areas, and
  per-CPU initialization rejects overwriting nonempty state.
- The x86 payload binds its mapped per-CPU array, initializes each entry in
  the original loop order, and stores the real `delayed_vfree_work`
  trampoline instead of the sentinel. No vfree is queued during the silent
  pre-scheduler boot window.

## Evidence

- `cargo test -p vmalloc --test vfree_tests`: 11 passed, including
  `bound_percpu_state_completes_through_mapped_storage`. The regression
  verifies one queued item and zero releases while paused, then two areas
  and five pages released through the external array.
- `python3 tools/tests/context.py --exercise
  docs/evidence/workers-bound/workspace-final.log.gz`: **1825 passed**, exit 0.
  The original log is retained beside this record.
- The initial `workers-bound-20261226a` image built and passed `xtask verify`,
  but its matrix exposed an incorrect contiguous-array assumption: per-CPU
  instances are separated by the per-CPU unit size. The binding was corrected
  to base-plus-stride, and the regression now uses a padded stride on CPU 1.
- Manual probes without `FERRINUX_QEMU` used host QEMU 11.2.0 and hit its
  documented IDENTIFY words-80/93 drift. The stride-corrected image passed a
  probe and the full matrix with `FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64`:
  **20/20 checks passed**, all boots reached the model. See
  `matrix-stride2-summary.txt` and `matrix-stride2-logs.tar.gz`.
- The whole-allocation-bind Miri regression passes; see `miri-final.log.gz`.
  The final `workers-final-20261226a` image passed `xtask verify` and its
  QEMU 11.1.4 matrix passed **20/20 checks**, all boots reaching the model.
  Image SHA-256: `6d7628991139a4831d55675ffe7bf001407a27f17d2a778a4dc20b392c992809`.
  See `matrix-final-summary.txt` and `matrix-final-logs.tar.gz`.
- `python3 tools/tests/context.py --verify workers
  docs/evidence/workers-bound/verify-workers.log -- tools/oracle/workqueue/run.sh`
  passed at `9b9182efc67ad28f22174e053c3639e3c77b56a1`: the committed harness
  independently ran both sides and matched all internal and external
  observations. See `verify-workers.log`.

## Open gates

A real system workqueue owner and a live deferred-free caller remain open;
the payload does not invent a boot-time vfree to fill that gap. The bounded
area table, real SMP worker scheduling, and CPU-hotplug interleavings also
remain unverified. `workers`, `flush`, and `offline` stay `recheck`.
