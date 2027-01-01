# SLUB creation-error consumer boundary — 2027-01-02

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; active obligation `smp`
remains **recheck**. This is a bounded cache-creation error-boundary repair,
not a claim of full SMP, registry, NPROC, or rewrite completion.

## Contract and reproduced mismatch

Pinned `__kmem_cache_create_args` returns creation errors through one outer
boundary. With `SLAB_PANIC`, every faithful creation error uses
`__kmem_cache_create_args: Failed to create slab '<name>'. Error <errno>\n`
after the lower-level creation transaction has performed its required cleanup
(`mm/slab_common.c:318-408`; `mm/slub.c:8815-8911`). The Rust consumer instead
special-cased only `InvalidCacheGeometry`; invalid flags and free-pointer
offsets panicked with lower-level Rust text, while descriptor, node, sheaf,
and per-CPU allocation failures returned errors without the consumer panic.

The distinguishing public-caller inputs are invalid flag bit 31, an invalid
free-pointer offset, descriptor allocation exhaustion, node initialization
exhaustion, sheaf initialization exhaustion, and a per-CPU backend returning
no area. The predictions from the pin are `-EINVAL` for the first, second, and
node cases and `-ENOMEM` for the allocation cases, with registry/rollback state
preserved. `before-consumer-boundary.log` records all five initially added
cases failing on the unchanged implementation: two wrong lower-level panic
messages and three returned errors (`ZallocOom`, `NodeInitFailed`, and
`SheafBootstrapFailed`). The per-CPU case was added with the shared boundary
coverage.

## Repair and ownership

`rust/mm/slub/src/create.rs` now routes all consumer errors through one
`creation_failure` boundary. The lower-level free-pointer and flag panic
special cases were removed. `rust/mm/slub/src/init_chain.rs` shares the
pinned errno mapping with the existing boot/km alloc creation path:

- `-EINVAL`: invalid flags, invalid free-pointer offset, invalid geometry,
  and node initialization failure;
- `-ENOMEM`: descriptor allocation, sheaf initialization, and ordinary
  per-CPU allocation failure.

Rollback still completes before the consumer panic. Registry-cap and
unsupported per-CPU model errors have no invented Linux errno and remain
explicit errors. Non-`SLAB_PANIC` warning/stack-dump behavior is not claimed
by this unit.

## Completed checks

- `before-consumer-boundary.log`: intentional red reproduction, 0/5 passed.
- `after-consumer-boundary.log`: the initial five public-caller regressions
  pass after the repair.
- `slub-complete-debug.log` and `slub-complete-release.log`: explicit
  `cargo test --locked -p slub --lib --tests` and release equivalent, each
  33 targets and 433 passed, 0 failed, 0 ignored. The library target is
  included; the default integration-only runs are retained separately and
  are not represented as complete gates.
- `clippy.log` and the formatting check pass for `slub`.

Workspace debug job `102028d79919` and release job `392f08c60da2` both exited
0 with 442 result lines and 2765 passed, 0 failed, 0 ignored. Their raw logs
include all new regressions and match the staged Rust input snapshot. Payload
build job `04394a954021` and verification job `f612f1402b14` also exited 0;
image SHA256 is `ba275871d345bef69e2b9dc9a561453ed0d5fd8100df1e44d5b55ccffb8fb711`.
Full matrix retry job `88aa06cad3aa` passed 20/20 with complete raw logs and all
eight boots on attempt 1; `matrix-final/` and `matrix-final-audit.log` preserve
the evidence and independent replay. The earlier `0e7ca65e4ff2` capture is
retained as rejected in `matrix-rejected.md` and `matrix-truncated/`, and the
focused complete reproduction is in `reg512-repro/`. This is a bounded SLUB
repair, not full rewrite or SMP closure.
