# Memory management audit and regression checks

The incoming range on main was 435f1f49..6cd8043e (119 engineering commits).
The last commit changed only the registry design note and progress. The
118-commit source audit covered the paths of 6769bbe1 and intermediate
changes, with targeted review and reproductions. The pin is Linux v7.3.9
d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5. No obligation closes here.

## Reproductions and repair

- RCU. In arch/x86/kernel/smpboot.c:277-301 a CPU reports startup before
  online publication. SlubState can migrate independently of the RCU
  bank. At 6769bbe1, a BSP poll followed by migration to CPU 1 and a
  synchronize panicked. The earlier BSP-only implementation missed that
  CPU entirely. Explicitly initializing both CPUs was the positive control.
  The fallible task poll now checks the caller, GP and reader masks under
  the same guards as GP progress. An unavailable CPU returns its ID.
  Busy guards defer progress. The SLUB test retains a real queued slab,
  then frees it exactly once on retry after startup. The direct task
  wrappers still enforce their caller preconditions.
- Page references. include/linux/page_ref.h:193-256,284-305 and
  include/linux/atomic/atomic-instrumented.h:440,597,1179,1351,1501
  require full ordering of successful value-returning operations.
  Compare before-ir.txt with after-ir.txt from
  `cargo rustc --release --locked -p buddy --lib -- --emit=llvm-ir`.
  The free_page last decrement changed from monotonic to seq_cst.
  Conditional failure stays relaxed. The two-owner test checks publication
  at final put. Native runs alone cannot prove weak-memory behavior.
- BackedObjectPool. The old pool supplied no constructor to the freelist
  builder. Linux mm/slub.c:3696-3722 uses next_slab_obj and setup_object
  before writing links. The test checks all 16 calls and the first object's
  contents across recycling. A separately injected stale record head with
  the same inuse was silently overwritten in 6769bbe1. Pop, push and
  rollback now validate both fields against the snapshot used for CAS.
  The pool remains exclusive. This fault injection exercises inconsistency,
  without claiming a production race.
- MAP_FIXED. Replacing the middle page in 63 disjoint three-page VMAs
  on 435f1f49 hit index 64. Both stores returned ENOMEM at 15c48a06.
  At 7ab4d69c and 6769bbe1 the inline store returned ENOMEM with 64
  survivors while the backed store succeeded with 65. The backed path now
  reserves temporary space only for boundary splits. Preserve merge first
  and allocation before release, including the post-clear gap on failure
  (mm/vma.c:2723-2741,2950-3004). Test 62 and 63, compare both stores,
  charge and gap, then retry with mergeable protection. The model cap of
  64 is independent of Linux max_map_count and remains a deviation.
- MADV_REMOVE. Both endpoints incorrectly unmapped a private anonymous
  page and decreased locked_vm for a locked mapping. Two local test
  expectations encoded this mistake. Linux mm/madvise.c:1023-1066
  rejects locked or missing file backing with EINVAL and non-shared or
  non-maywrite files with EACCES. The VFS-aware walk holds a file reference
  across vfs_fallocate, preserves the VMA and passes the per-VMA byte
  offset and size with PUNCH_HOLE and KEEP_SIZE. The test injects EIO,
  retries, and checks file bytes, VMA identity and reference balance.
  Metadata-only callers cannot punch a file and get EOPNOTSUPP for an
  otherwise eligible mapping. File count overflow is a model error.
  Live mmap locking, userfaultfd, shmem, file resolution from syscalls and
  actual filesystem storage remain open.

## Evidence

`before.tar.gz` contains the scratch probes and original logs. In a
disposable rust/ export, append check_capacity to mm/mmap/tests/slab_mm_tests.rs
(use capacity_base on 435f1f49), append check_pool and check_head to
mm/slub/tests/pool_tests.rs and install check_rcu and check_vm as
mm/slub/tests/audit_cpu.rs and mm/mmap/tests/audit_vm.rs. Use rcu_control
instead of check_rcu and AUDIT_SMP_INIT=1 for the initialized control.
Run the applicable targets with `cargo test --locked -p slub -p mmap
--test pool_tests --test slab_mm_tests --test audit_cpu --test audit_vm
--no-fail-fast audit_ -- --nocapture` and repeat in release. The OBS lines
are observations. Only the panic causes a nonzero exit. Logs named base,
prev, intro, target and final correspond to 435f1f49, 15c48a06, 7ab4d69c,
44dda407 and 6769bbe1. The intermediate parent and introduction checks
were debug only.

The staged change list is in inputs.txt. The six focused targets passed
96 tests. Clippy passed on all targets of buddy, rcu, task, slub and mmap.
Formatting passed for the last four crates and both edited buddy files.
The two 390-line buddy crate formatting reports match after checkout root
normalization. They concern nine untouched files. No unsafe block or
layout changed. The existing pool Miri run on c3186f0a predates these
changes. Fresh Miri remains unverified. The SMP group requires 13,312 MiB
by default and another run holds the Miri slot.

The workspace jobs used CARGO_BUILD_JOBS=2 and RUST_TEST_THREADS=2.
The staged debug gate passed 2,051 tests in 357 blocks with zero ignored.

## Range and file checks

`python3 tools/oracle/vma/compare.py` passed the 26 reference tests and
matched 35 observations across six groups, including all four fixed
replacements (vma.log.gz). Move return and page-table effects remain open.

`punch.tar.gz` holds the separate host probe and observations. Extract into
a disposable export containing the staged rust/ inputs. From that export
run `bash build.sh /absolute/path/to/pinned/linux` and then in rust/ run
`cargo test --offline --locked -p mmap --test audit_punch -- --nocapture`.
Strip the ROW prefix from output rows and compare with linux.txt.

The driver compiles the pinned madvise_remove, shared/maywrite predicates
and vma_start_pgoff. It supplies the x86 page shift, flag representation,
instrumented lock and file reference calls and an injected fallocate
result. It checks the lock drop and reacquisition and the extra reference
on the C side. The Rust side uses the VFS model and a file-operation hook.
Both use one three-page VMA at page offset seven. The columns are backing
class (anonymous, missing host, valid file), locked/shared/maywrite bitset,
injected error, first page, result, calls, mode, byte offset, length and
final reference count. All 144 rows matched, including 120 EINVAL,
18 EACCES, three EIO and three successful punches. The missing-host case
uses a failed file resolution in Rust. The observations cover the VFS
boundary without testing a running filesystem or concurrent unmapping.

## Release and boot

The release workspace passed the same 2,051 tests in 357 blocks with
zero ignored. Both profiles reported the existing i2c_i801 and
zone_memmap_oracle_dump warnings. The constructor oracle matched the
three existing scenarios byte for byte. That corpus covers the sheaf
path. The additional native pool test covers BackedObjectPool.

In a staged Rust export, the temporary test in reader-race.tar.gz ran
256 iterations per profile with a CPU 0 reader held across CPU 1 startup
and a simultaneous CPU 1 poll. The first call either rejected an early
caller or remained pending. Retry retained an existing target and could
finish only after unlock. Run `cargo test --locked -p task --test
startup_race -- --nocapture` in rust/ in both profiles. This test does
not race reader unlock against boot or exercise live scheduler migration.

The build and xtask verify passed. The record is
`dist/build-record-mm-audit-6cd8043e.json`. The SHA-256 digest in
boot.log.gz matches the record before and after the matrix. QEMU
passed 20/20 comparisons across eight boots without retries. The regular
condition checks skipped missing metadata. See matrix.tar.gz for the
attempt logs and comparison windows. The build logs retain warnings.
These results cover boot windows only.
