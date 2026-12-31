# Superseded setreuid prerequisite candidate

This directory preserves the first `setreuid` implementation attempt and its
verification artifacts.  It is **not** the final candidate: subsequent review
found that registry allocation failures were returned as `ENOMEM` instead of
the pinned `EAGAIN`, that same-ucount `setreuid` unnecessarily required an
NPROC producer, and that `setuid`/`setresuid` did not update `PF_NPROC_EXCEEDED`.
The follow-up candidates and their evidence are under
`docs/evidence/smp-locking/setreuid-final-20261231/` (attempt 1, now superseded)
and `docs/evidence/smp-locking/setreuid-final2-20261231/`.

The earlier image `083a97fcb996ed1c0be40bd26db30e6947c5e650d82186127235ffc7422e45df`
and the 42-line probe-window comparison, 2,453-test workspace log, and 20/20
matrix are historical results for this superseded source snapshot only.
`failed-early-boot.log` preserves the earlier early-boot allocator failure that
led to static initial root registration.
