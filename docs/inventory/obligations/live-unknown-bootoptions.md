# Unknown boot-option collection — bounded milestone

Status: partially addressed; the active `smp` obligation remains **recheck**.

The pinned `unknown_bootoption`/`print_unknown_bootoptions` path now has a
Rust argv/envp model and a live memblock producer.  Bare unknown options are
collected in argv order, valued options in envp order with the pinned pre-repair
name duplicate rule, and the first notice is emitted before the after-dashes
`set_init_arg` pass.  The name tables are extracted from the pinned defconfig
vmlinux (554 `__param` and 345 `__setup` entries); they do not implement setup
handlers.  The real unknown-string buffer is allocated, formatted, printed with
`KERN_NOTICE`, and freed through `memblock_phys_free`.

Candidate image `2f1582ce602f351d6b5681c581f33efb65bcbb993c8af4b8a6580cb8e9a8aa6f`
passes build/verify, workspace job `9457fe0871c1` (**2,550 passed**, zero failed
and zero ignored), and Q35 matrix job `af198058f495` (**20/20 DIFF-PASS**, all
boots on attempt 1).  Eighteen normal paired probes, including seven quote forms,
match unknown-option messages and successful termination; the `quiet` control separately remains a full-console
DIFF-FAIL because its loglevel suppression is not implemented.  Three overflow
probes match the exact panic messages but not termination: reference exits `4`,
while the candidate reaches the timeout with `3` after `halt_forever`; they are
message-level passes only.  The live GDB
witness confirms the formatted extent and reserved-count/total release.

The following remain open:

1. Initial exec-stack argv/envp construction and use of the collected arrays.
2. Malformed non-early setup-handler return values and complete handler
   integration; the generated tables contain names only.
3. Unknown-string allocation-failure injection and its serial diagnostic.
4. Full per-message severity and debug-record parity, including `loglevel=6`;
   see [early loglevel](live-early-loglevel.md) for the replay producer.
5. Panic termination parity, the initial NPROC/reservation-geometry DIFF-FAIL,
   and the other recorded VFS, PM/VT8237, registry/`krealloc`, and SMP gates.

Evidence: `docs/evidence/smp-locking/unknown-bootoptions-20261231/`.
