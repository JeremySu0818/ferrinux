# Superseded setreuid candidate: attempt 1

This directory preserves the first corrected candidate, including its build,
live differential, workspace log, and Q35 matrix.  It is not the final source
snapshot: a subsequent fail-closed review found that selecting an idle task
pool slot could expose its default credential and prepare a transition because
zero ownership handles were replaced with computed handles.  The pool-slot
regression and the required `NotCreated` behavior are fixed in the follow-up
candidate under `docs/evidence/smp-locking/setreuid-final2-20261231/`.

The image `160e0564033ab914913b49ab2ed26962c69707be65241feb911474d22156be82`,
2,460-test workspace result, 42-line differential, and 20/20 matrix are
historical results for attempt 1 only.  The exact memblock-estimated NPROC
producer also remains a separate open parity gate in both candidates.
