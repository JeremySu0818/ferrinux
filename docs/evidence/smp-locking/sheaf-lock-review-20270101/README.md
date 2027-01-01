# Non-RT sheaf locks

Base 0a96b5a1a3, Linux d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5.
In mm/slub.c:4850, alloc_from_pcs calls local_trylock before accessing
this_cpu_ptr. In include/linux/local_lock_internal.h:145-217 the plain
variant disables preemption before checking ownership and undoes that
increment on contention. The IRQ-save variant saves flags instead. Both
release ownership before restoring the corresponding CPU state.

The shared guard previously published the owner before incrementing
depth. Its acquire-release CAS now publishes the increment. The serialized
path also brackets the check. An unrepresentable increment declines the
attempt to preserve the outer depth. The model still tracks ownership
separately from the per-CPU struct and does not implement RT locks.

The nested sheaf test observed 2 instead of 1 before the fix. It now
observes 1 with interrupts initially on or off, restores the original
flags on exit, and checks migration rejection and retry with depth zero.
The shared test covers contention and overflow. Existing unwind and
concurrent allocation/free tests remain enabled.

Run from rust/ with CARGO_BUILD_JOBS=24.

    cargo test --locked -p slub --test smp_ownership_tests irqsave_excludes
    cargo fmt --check -p slub
    cargo clippy --locked -p slub --all-targets
    cargo test --locked -p slub --lib --test lock_tests --test smp_ownership_tests --test defer_tests

See before.log.gz and focused.log.gz (64 passed). The JSON receipts
give the remaining commands. Workspace 2665 and optimized SLUB 415 plus
5 explicit unit tests passed. Q35 passed 20/20 with eight first attempts
using the sibling QEMU 11.1.4 build. matrix.tar.gz preserves attempts.
These tests do not trace real scheduler migration or IRQ delivery on the pin.
