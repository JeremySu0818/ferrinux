# Boot conditions and native formatting

Replayed the four regular main-final-20261230 boots using the runner paths
after matching the saved serial logs byte for byte and checking the original
image hash. All seven conditions matched in each case. Missing metadata and
a different memory configuration were rejected. The comparator self-test passed.

The fresh conditions-20261230 image passed xtask verify and all 20 matrix
checks on eight first-attempt boots. All eight metadata files matched the
build hash and reference conditions, accounting for the meminfo flag.
The staged workspace passed 2141 tests. Six-crate rustfmt passed after
formatting ten fs-core and buddy files.

The local review covered 24 commits through 89850afc including the merge.
The second merge parent matches the merge result. CPUHP rollback now retains
the original error after a second failure. The AP publication protocol still
relies on serialized control CPU execution. Per-CPU RCU boot snapshots,
reader cleanup, migration and callback storage remain bounded models.
The integrated descriptor tests cover the anonymous inode flag correction.
Historical boot receipts that skipped metadata are not full condition checks.
