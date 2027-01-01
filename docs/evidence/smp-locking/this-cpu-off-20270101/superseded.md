# Superseded, uncommitted `this_cpu_off` candidate

This directory preserves the earlier experimental candidate and its raw build,
live, failed-matrix, focused-probe, and passing-rerun evidence. It is **not** a
committed implementation or current verification claim.

Semantic review found that the candidate routed `per_cpu()` topology callers
through `this_cpu_off`, conflating it with the separate `__per_cpu_offset[]`
array. It also used that value for direct current-CPU reads whose x86 semantics
do not justify the substitution. No live payload `raw_cpu_ptr` caller justified
retaining the claim through those unrelated paths.

The candidate was restored to HEAD and is not part of the current implementation.
The live-verifiable `__per_cpu_offset[]` replacement and its separate evidence
are in `docs/evidence/smp-locking/percpu-offset-array-20270101/`. The original
failed attempt remains preserved here; the later passing rerun does not make the
superseded candidate valid.
