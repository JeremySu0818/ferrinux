# Dependency closure

This is the authoritative register of known dependency work. It covers
audited paths, not all of Linux. See [PLAN](../../PLAN.md) for the update
rule. New findings belong here. Keep long explanations and logs in linked
records. A row names a consumer and the prerequisites it needs for closure.
Use `python3 tools/tests/dependencies.py ID` to preview consumers and
`python3 tools/tests/dependencies.py --reopen ID` to invalidate that set.
Review IDs against the actual call graph. No file change detector can
infer every semantic dependency.

`recheck` means changed input or newly available integration to review first.
`work` has a feasible next operation, even inside a cycle. `wait` requires
an unresolved ID. `closed` requires all inputs closed and a repository-relative
evidence file covering integration, configuration and consumer checks.
Keep closed rows for future invalidation. A dash means no recorded input
or proof. IDs are stable. Separate prerequisites with spaces.

| ID | State | Needs | Affected path and required check | Proof |
|---|---|---|---|---|
| ctor | closed | backing | alloc_from_new_slab and sheaf refill. Remove 4096-byte scratch limit, verify constructor ordering and failure unwind before committing freelist state. | docs/evidence/ctor-scratch/README.md |
| reclaim | recheck | grace discard | RcuQueue, flush_rcu_free and sheaf callbacks. Preserve pending work and ownership on overflow, callback failure and requeue. | docs/evidence/grace-cycle/README.md |
| discard | recheck | reclaim smp | __slab_free, barn flush and shrink. Retest flagged and plain caches, failed detach, page reuse and counters through actual callers. | docs/evidence/grace-cycle/README.md |
| grace | recheck | smp task | kernel/rcu, SLUB and XArray. Replace injected progress with real quiescence and test a reader spanning enqueue. | docs/evidence/grace-cycle/README.md |
| task | recheck | smp | task_struct storage, current-task access and the per-task rcu_read_lock_nesting + rcu_read_unlock_special fields. The per-task state prerequisite of the grace row's G-2/G-3 reader machinery; establish task identity, migration-safe fields and reader nesting transitions through real callers. | docs/evidence/current-task-percpu-20270101/README.md |
| e820 | recheck | - | E820 resource array/tree, early/deferred transitions, IOAPIC and ROM producers, RID/link storage, and insertion reports. Repaired debug c4fd50a1643d and release 2f1df1050322 each passed 2744 tests; coalescing-safe debug 773117ba656b and release 79f56d8cde79 each passed 2751 tests. BAR/ACPI producer and PNP window corrections passed debug b40ba995faf5 and release 3c6cf7434241 (2757 tests each on 38 files). Image fb6d… failed at the PNP gate. Decoder image 08172e… verifies; regular boot job d49b2ce034f0 failed at the ACPI root-window gate. The stale flag assertions are repaired in staged source; debug 8032d5d8af0c and release 92b8defafc4f each passed 2757 tests on the new 38-file snapshot; fresh image adcc08d5… verifies; regular boot job f29d433c038d failed at the PNP gate after passing the ACPI root gate; the IOAPIC name-length gate is repaired in staged source; debug ee69871c3db2 and release 151ef6cabce7 each passed 2757 tests on the new 38-file snapshot; fresh image aca5b7fc… verifies; regular boot job d1b945c2d4f3 passed ACPI/PNP/IOAPIC but failed at level-6 device run after the ttyS0 probe; level-6 census repair passed debug c7800c485319 and release 77b4f46515a2 (2757 tests each) on the new 38-file snapshot; fresh image 1e3cf2d5… verifies; regular boot job c5dc2293d662 passed RAN-TO-END/QEMU 99; full matrix job acd452d017f2 failed 19/20 with only reg512 lacking a completion sentinel; focused 512 MiB reproduction passed DIFF-PASS; full matrix rerun job 80c83489dcc9 passed 20/20 with all comparisons DIFF-PASS. The later late-attachment guard snapshot passed debug 203cb906ae9e and release 1b24591125bb (2757 tests each); its payload build/verification and full matrix d3f7a0d86261 passed 20/20, so the earlier image/matrix are historical. Corrected image 7f25… failed later at the endstate gate. The first implementation and image 031165… are invalidated; boot job 5d776c1e9ba2 is record-only. Image f045d855… verifies but boot job 97a405e45d44 failed at that gate (QEMU timeout), with evidence in focused-current/. Earlier boot jobs failed later at the PNP gate; the earlier failed matrix remains record-only. Root-window/physical-node ownership is a separate ACPI/PCI unit; NPROC remains independent. | - |
| smp | recheck | - | SlubState, CPU sheaves, node lists and freelist. Exercise real IRQ exclusion, lock ordering, CPU migration and atomic retries. | docs/evidence/smp-locking/hotadd-device-check-20261230/README.md; docs/evidence/smp-locking/slab-geometry-20270102/consumer-final/assessment.md; docs/evidence/smp-locking/smp-defer-cleanup-20270102/assessment.md |
| irq | recheck | smp reclaim | kfree_nolock and deferred_percpu_work. Connect irq_work delivery, drain object and RCU queues, test requeue and contention. | docs/evidence/irq/README.md |
| workers | recheck | smp | kernel/workqueue and delayed_vfree_work. Demonstrate queued per-CPU execution, cancellation and completion before teardown. | docs/evidence/workers-bound/README.md |
| offline | recheck | smp | CPUHP_SLUB_DEAD and slub_cpu_dead. Register lifecycle callbacks and exercise __pcs_flush_all_cpu with populated sheaves. | docs/evidence/offline-cpuhp/README.md |
| flush | recheck | workers offline discard irq | pcs_flush_all, kmem_cache_shrink and memory offline. Verify all online CPUs drain before node shrink, and dead CPUs are handled separately. | docs/evidence/flush-queue/README.md |
| backing | closed | - | Buddy and SlabTable. Replace bounded chunk and metadata pools with owned page storage. Verify mapping, fallback and release under pressure. | docs/evidence/backing-owned-pages/README.md |
| registry | recheck | backing | kmem_cache, the all-slabs/cache lists and kmem_cache_create. Replace the bounded CACHE_CAP registry array with dynamic cache storage. Verify creation, iteration, destruction and counts beyond the cap. | docs/design/registry-dynamic-storage.md |
| large | recheck | backing discard | kmalloc_large, kzalloc, kcalloc, krealloc and kfree. Verify zeroing, copy, old allocation on failure and charge reversal across size classes. | docs/inventory/obligations/live-krealloc-copy.md |
| pool | recheck | backing ctor discard | BackedObjectPool. Audit direct free_pool release, cache flags, multi-slab growth, exhaustion and reuse. | docs/inventory/obligations/live-pool-release.md |
| files | recheck | pool grace | SlabFileTable, FileStore, fd growth, dentry names and final fput. Exercise reference transfer, release and stale handles through VFS. | docs/inventory/obligations/live-pool-release.md |
| policy | recheck | files | Cred and LSM callbacks in permission, open and truncate. Integrate real credentials, ACLs, fsnotify and denial cleanup. | - |
| vmas | recheck | pool grace | SlabMmStruct and VmaStore. Replace fixed index and scratch arrays with Maple Tree semantics. Verify splits, failure, accounting and TLB effects. | docs/inventory/obligations/live-vma-split.md |
| dispatch | recheck | files policy vmas | Syscall entry, devtmpfs and process address spaces. Exercise the migrated stores from actual userspace and compare pinned outcomes. | - |

## Audit basis

- The ACPI bounded lineage moves `acpi_subsystem_init()` before `rest_init`,
  models the observed `NoHwResponse` diagnostics and `disable_acpi()` flags,
  and suppresses disabled MCFG/`_OSI` legs.  The follow-up disabled-PCI
  candidate passes 2,256 tests and Q35 matrix `0d3ef364ff40` 20/20 on image
  `3ab31d87…`; its no-MCFG differential matches through final PCI quirks and
  stops at the level-6 device gate.  The disabled fixed-button/legacy-serial
  path, NVS/calibration deferrals, early removal, full RCU/uevent/online, and
  other SMP gates remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/acpi-enable-disable-20261230/`.
- The early-admission unit separates ACPICA handler eligibility, attached CPU
  ACPI-device presence, and completed GPE/notify work.  Its final image
  `58250b01…` passes workspace 2,268 tests and Q35 matrix `3796b3c2e2bd` 20/20;
  stopped SMP/interpreter/root and running controls match.  The original
  uncontrolled early probe is host-timing sensitive, and full workqueue
  interleaving, production RCU/uevent/online, and other SMP gates remain open;
  `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/early-admission-20261230/`.
- The SLUB offline RCU bridge adds the required second migration leg for
  per-CPU deferred-reclamation queues, with fresh barrier IDs and retry-safe
  completion/error state.  Its final image `21ac9765…` passes workspace 2,270
  tests and Q35 matrix `4a0ac5e7ab6d` 20/20; the running remove/reinsert
  differential matches.  Full RCU/IRQ/uevent and other SMP gates remain open;
  `smp` and `grace` stay `recheck`.  Evidence:
  `docs/evidence/smp-locking/rcu-offline-bridge-20261230/`.
- The uevent/MODALIAS unit connects raw kobject environments and platform/
  single-HID aliases to NETLINK_KOBJECT_UEVENT group-1 queues, with the
  pinned fourth postcore initcall and real PF_NETLINK registration. The
  earlier image `ed25dcae…` remains verified at workspace 2,275 and matrix
  `08788e927025` 20/20. The current AMD family-0x0f x86_capability candidate
  adds raw/scattered/speculation collection, dependency and forced-mask
  handling, SMP common-mask reduction, and live production-callback MODALIAS
  evidence on image `81eb4fac…` (2,286 tests; final Q35 matrix `7a43df6fd1d3`
  20/20). Other vendor/family and
  heterogeneous AP canonicalization, auxiliary and multi-ID ACPI/OF MODALIAS,
  general socket/sysfs, listener lifecycle and full RCU/IRQ/online gates
  remain open; do not substitute a hard-coded or raw partial bitmap. `smp`
  stays `recheck`. Evidence:
  `docs/evidence/smp-locking/cpu-capability-20261230/` and
  `docs/evidence/smp-locking/uevent-netlink-20261230/`.
- The kobject sysfs-link follow-up validates live parent/target state, preserves
  the root `NIL` control, and normalizes C-string names. Its isolated baseline
  fails 19/2 tests; the fixed kobject tests pass 21/21 in debug and release, and
  all driver-base tests pass. Image `00220dc5…` passes `xtask verify` and a
  standard Q35 boot; workspace job `2d7d127d3d5c` passes 2,367 tests and matrix
  job `4546b4077d19` passes 20/20. The dynamic-name candidate adds fallible side
  storage for long link names, stable IDs, full duplicate/removal/reuse, and
  table-backed observation. Image `55bef9e2…` passes `xtask verify` and workspace
  job `ca51111c9f04` with 2,463 tests; standard Q35 matrix job `6030086d8d00`
  passed 20/20 with all boots on attempt 1. General sysfs/VFS, arbitrary-length kobject/kernfs node names, a live
  long-name producer, and the separate kernfs target lifetime remain open; do not
  substitute a kobject refcount for that ownership model. Evidence:
  `docs/evidence/smp-locking/kobject-dynamic-names-20261231/` and
  `docs/evidence/smp-locking/kobject-link-20261231/`.
- The bounded timeout unit adds `net-core` to `time-timer` for live jiffies and
  uses the integrated init current/comm/PID producer for negative-second
  warnings. Its native ABI differential, workspace, and Q35 matrix are preserved
  in `docs/evidence/smp-locking/timeout-impl-20261231/`; deferred reset logging,
  contention/IRQ behavior, and general scheduler/SMP gates remain open.
- The bounded route/deferred unit adds a real `RTM_SETLINK` producer, dynamic
  device/ACK ownership, deferred printk storage, and a validated `nanosleep`
  consumer of the live timer/IRQ path.  Final differentials, 2444 workspace
  tests, and matrix `5b4612a639bd` (20/20, no retries) are preserved in
  `docs/evidence/smp-locking/route-deferred-20261231/`.  `dispatch`, `irq`,
  `task`, and `smp` remain `recheck`: mixed-queue ordering, hrtimer scheduling,
  console-offload/IRQ interleaving, and full RCU/IRQ/online/SMP parity are not
  closed by this bounded evidence.
- The RAR0 candidate adds an optional route-MAC writer for the probed Intel
  ifindex, with validation, BAR0 MMIO writes, readback verification, and
  failure-preserving registry publication. Image `49681702…` passes `xtask
  verify`, workspace job `60bff07f4116` with 2,468 tests, and a 13-line live
  DIFF-PASS with identical QEMU-monitor RAR0 values; standard Q35 matrix job
  `d18dc867dc73` passed 20/20 with all boots on attempt 1. Route-cache/TX reset, other RAR entries, live Intel
  MTU ranges, broader route operations, and full RCU/IRQ/online/SMP parity remain
  open. Evidence: `docs/evidence/smp-locking/route-rar0-20261231/`.
- The `setreuid` prerequisite unit adds dynamic user/ucount ownership,
  prepared-credential commit/abort, commoncap/SELinux prepare and fix hooks,
  syscall 113, and fail-closed handling for unpublished task slots. Initial
  root objects remain static for early boot; later objects use fallible dynamic
  storage. `set_user`/`set_cred_ucounts` allocation failures map to `EAGAIN`,
  preparation failures to `ENOMEM`, same-ucount no-ops do not require an NPROC
  producer, and UID transitions update the destination NPROC flag. Final2 image
  `13776c26…` passes `xtask verify`, workspace 2461 tests (job `e6d6bdada950`),
  and the 42-line live DIFF-PASS (job `04ec2deace72`); Q35 matrix job
  `b2bfad5e50ff` passed 20/20 (one `reg2048` PIT retry; the other seven boots
  were first-attempt successes). Evidence:
  `docs/evidence/smp-locking/setreuid-final2-20261231/`; earlier candidates are
  superseded. The final NPROC milestone on image `c0304329…` now snapshots the
  flag-aware memblock estimate before `acpi_subsystem_init`, preserves reservation
  flags, and models the dedicated brk/page-table arena and used-extent reservation.
  It passes `xtask verify`, workspace job `5d90d795388a` (2,478 tests), and Q35
  matrix job `0348e1744672` (20/20). The exact-image probe remains a DIFF-FAIL:
  reference NPROC 7881 versus Rust 8030, with matching error/fault results. The
  mismatch tracks cross-image reservation geometry and is not hidden by a synthetic
  reservation. Evidence: `docs/evidence/smp-locking/nproc-order-final-20261231/`.
  The runtime mutation follow-up on image `ef69b96b…` adds current/max pairs and
  current-init-task `setrlimit`/`prlimit64`; workspace job `68fa78cc773b` passed
  2,483 tests and final Q35 matrix job `c8f86ca41c01` passed 20/20 with no retries.
  Its 31-line post-initial differential matches while the initial geometry mismatch
  remains open. Evidence: `docs/evidence/smp-locking/nproc-mutation-20261231/`.
  The memblock trim follow-up on image `53da317a…` adds the pinned post-ingestion
  partial-page trim and incremental `total_size` accounting. Workspace job
  `5c74051ec273` passed 2,532 tests, build/verify `ee1e78f963c6` passed, and Q35
  matrix `e63b8a7c2f2f` passed 20/20 with no retries. Its initial NPROC probe is
  still DIFF-FAIL (reference 7881 versus Rust 8029); reservation geometry remains
  open. Evidence: `docs/evidence/smp-locking/memblock-trim-20261231/`.
- The initial direct-map follow-up connects `arch/x86/mm/init.c` and
  `init_64.c` to the live setup_arch caller after `reserve_real_mode`, the
  existing brk/memblock owners, and the later initrd/ACPI/per-CPU mapped-bound
  consumers. Its four-level `nokaslr` producer and allocation backends have
  host and matched-QEMU evidence; KASLR, a live post-bootmem caller, and exact
  reservation geometry remain open. Evidence:
  `docs/evidence/smp-locking/nproc-node-identity-20270102/direct-map-producer-20270102/`.
- The nosave allocation follow-up on image `09ba408d…` allocates and links real
  32-byte nosave nodes. Workspace job `716de328b4f7` passed 2,532 tests,
  build/verify `ef9ef577ce91` passed, and Q35 matrix `3b8183f43399` passed 20/20
  with no retries. Its initial NPROC probe remains DIFF-FAIL (reference 7881
  versus Rust 8029); allocation-failure induction and other reservation producers
  remain open. Evidence: `docs/evidence/smp-locking/nosave-alloc-20261231/`.
  The command-line buffer follow-up on image `c0365831…` allocates saved and
  static copies in C's failure order and wires them to the echo and blacklist
  consumers. Workspace job `27fda5d88bdb` passed 2,532 tests, build/verify
  `63c4f72f22ca` passed, and Q35 matrix `53d7834c3c71` passed 20/20 with no
  retries. Its initial NPROC probe remains DIFF-FAIL (reference 7881 versus Rust
  8029). First/second allocation-failure state witnesses are preserved in
  `docs/evidence/smp-locking/cmdline-alloc-failure-20261231/`; other direct
  zeropage consumers remain open. Evidence: `docs/evidence/smp-locking/cmdline-alloc-20261231/`.
  The initcall-blacklist follow-up on image `29137e8c…` replaces the fixed
  entry array with real per-token memblock nodes/strings and a persistent
  intrusive list. Workspace job `1fb507664a1e` passed 2,534 tests, build/verify
  `5084167086c9` passed, and Q35 matrix `a8e187bf245d` passed 20/20 with one
  PIT retry (`flag256` attempt 2). The equal-length matched/control `hpet_late_init` consumer
  differential passes on both sides. The initial NPROC probe remains DIFF-FAIL
  (reference 7881 versus Rust 8029). Bounded dynamic RegionList growth and the
  64-token capacity case are verified on image `0e1dc669…` (workspace 2,540
  tests and Q35 20/20); full failure-state parity and other command-line
  consumers remain open. Evidence: `docs/evidence/smp-locking/initcall-blacklist-alloc-final-20261231/`
  and `docs/evidence/smp-locking/memblock-region-growth-20261231/`.
  Full user-namespace, LSM/audit, other runtime-NPROC/sysctl resources/PIDs, and
  SMP gates remain open;
  `task`, `policy`, `dispatch`, `irq`, and `smp` stay `recheck`.
- The unknown boot-option follow-up on image `2f1582ce…` adds the pinned
  argv/envp collection, name-level `__param`/`__setup` classification, and the
  real memblock print/free producer. Workspace job `9457fe0871c1` passed 2,550
  tests and Q35 matrix `af198058f495` passed 20/20 with no retries. The shared
  `NextArg::remaining()` after-dashes accessor is covered by its regression and
  paired probes. The initial exec-stack follow-up on image `d52fbea4…` passes
  workspace job `e5c62d05c89e` (2,558 tests) and Q35 matrix `af1515357a98`
  (20/20, no retries); paired probes verify collected argv/envp vectors and
  actual `argv[0]` selection. Complete auxv/stack randomization, other
  setup-handler returns, quiet/loglevel console suppression, overflow
  termination parity, and the initial NPROC/reservation-geometry DIFF-FAIL
  remain open; `smp` stays `recheck`. The `nofsgsbase` suffix and ACPI
  empty-value results are verified by workspace jobs `16a412c7839c` and
  `fbd9059adfd5` and Q35 jobs `3b5af81e8003` and `3a960265d580`. The
  unknown-string allocation-failure diagnostic and orderly termination are
  verified by candidate job `b49be8a9ebaa` and reference job `0477f286e676`
  (targeted DIFF-PASS). Evidence: `docs/evidence/smp-locking/unknown-bootoptions-20261231/`,
  `docs/evidence/smp-locking/init-stack-argv-envp-20261231/`,
  `docs/evidence/smp-locking/unknown-bootoptions-alloc-failure-20261231/`,
  `docs/evidence/smp-locking/nofsgsbase-handler-20261231/`, and
  `docs/evidence/smp-locking/acpi-empty-handlers-20261231/`.
  The overflow-termination follow-up on image `51974e37…` adds length-gated
  indexed-FADT reset metadata and a real panic-timeout/emergency-restart path.
  Build/verify, final workspace job `f145ebf399d7` (2,565 passed), release
  focused tests, lint comparison, ten paired probes, and the live-FADT GDB
  control pass; Q35 matrix job `25fc49748491` passed 20/20 and the indexed-second-FADT
control also passed. Full panic
  backtrace, non-System-IO/PCI reset-register producers, EFI/BIOS restart, and
  `reboot=` modes remain open; `smp` stays `recheck`. Evidence:
  `docs/evidence/smp-locking/overflow-termination-20261231/`.
  The secure-exec auxv follow-up on image `7e774af8…` adds the bounded newc
  `AT_SECURE` producer and live ordinary/set-ID/no-group-execute evidence.
  Workspace job `d8faf4cb…` passed 2,568 tests; ordinary entries match with
  `AT_SECURE=0`, and set-ID controls match `AT_SECURE=1` while retaining the
  open `AT_EUID`/`AT_EGID` exec-credential mismatches. Q35 matrix job
  `0b9c02e32727` passed 20/20 (`reg512` and `flag2048` each reached the model
  on attempt 2 after one PIT retry); VDSO, CRNG, stack randomization, file
  capabilities, other LSM transitions, and `smp` remain open. Evidence:
  `docs/evidence/smp-locking/secure-exec-auxv-20261231/`.
  The inline exec-credential follow-up on image `38fec2f6…` commits set-ID and
  filesystem IDs before auxv construction. Build job `cf0a7e675810` and verify
  pass; workspace job `97212ca70d3c` passed 2,574 tests with zero failed or
  ignored, and probe job `94deaa95a108` matched all 20 producer-backed entries in
  ordinary, setuid, setgid, and no-group-execute variants. The 4096 MiB
  prepared-credential allocation experiment was reverted after a live page fault;
  its failed matrix is preserved. The inline cred_jar allocation model gap,
  VDSO, CRNG, stack randomization, file capabilities, other LSM transitions,
  and the independent `iopl` syscall/boot gate remain open. Q35 matrix job
  `a68416708d5b` passed 20/20; `reg256` reached the model on attempt 2 after one
  PIT retry, and both 4096 MiB cases passed on attempt 1. Evidence:
  `docs/evidence/smp-locking/exec-credentials-20261231/`.
  The IOPL/TSS follow-up on image `248da4fd…` adds per-task old-level and
  `CAP_SYS_RAWIO` raise checks, return-status/TSS separation, and the `mapall`
  bitmap with a writable GDT copy. Build job `450d3ee2b9d2` and verify pass;
  workspace job `810c613014b9` passed 2,577 tests with an exact staged-diff
  receipt, 74 release tests pass, and the payload retains the exact 46-warning
  Clippy baseline. Q35 matrix job `e087ae1ff0fa` passed 20/20 with every case on
  attempt 1. Probe job `abc51444b93c` passed the bounded return/RFLAGS
  differential; ordinary reference used attempt 2 after a missing-marker boot,
  and all other boots used attempt 1. Full `ioperm`, lockdown, GP-termination,
  and SMP TSS migration remain open.
  Evidence:
  `docs/evidence/smp-locking/iopl-transition-20261231/`.
  The unshared-`ioperm` follow-up on image `b21f397e…` adds lazy fallible bitmap
  allocation, range validation, bit set/clear operations, max/sequence updates,
  and unified TSS publication. Build job `e1453fa30db9` and verify pass;
  workspace job `7c0efd2862d7` passed 2,582 tests with an exact staged-diff
  receipt, 79 release tests pass, and the payload retains the exact 46-warning
  Clippy baseline. Q35 matrix job `40873ec22a9f` passed 20/20 with every case
  on attempt 1. Probe job `cda5aa082792` passed the bounded differential on
  attempt 1 for every boot, including bitmap-driven `out 0x501`. Bitmap sharing,
  lockdown, GP-termination, and SMP TSS migration remain open. Evidence: `docs/evidence/smp-locking/ioperm-20261231/`.
  The early-loglevel follow-up on replay image `91e07a19…` adds the signed
  early state producer and live console configuration. Workspace job
  `1c08538c6663` passed 2,554 tests; Q35 matrix `aabb1f3df00e` passed 20/20
  with no retries. `loglevel=6` severity and debug-record parity remain open;
  `smp` stays `recheck`. A later dquot `KERN_NOTICE` fix on image `9110a6b6…`
  is verified by workspace job `fdaa3c432078` and Q35 job `2d2be4465838`
  (20/20, no retries), with matching `loglevel=5` and default controls; full
  `loglevel=6` parity remains open. Evidence:
  `docs/evidence/smp-locking/early-loglevel-20261231/` and
  `docs/evidence/smp-locking/dquot-notice-20261231/`.
- The bounded userspace uevent netlink unit adds the explicit `net-core` to
  `kobject` dependency for `append_uevent_seqnum`, while ring-3 syscall
  routing owns user socket/fd state and the existing netlink queues own group-1
  delivery. Image `e9b2d995…` passes 2,292 workspace tests, `xtask verify`, and
  matrix `6f132f4475bf` 20/20; the two-message live differential verifies the
  payload and +1 sequence transition after normalizing only the absolute offset.
  General socket families/destinations/connected-multicast/blocking waits,
  randomized autobind CRNG parity, general sysfs, listener/RCU lifecycle and the
  other SMP gates remain open; `smp` stays `recheck`. Evidence:
  `docs/evidence/smp-locking/netlink-uevent-20261230/`.
- The scattered-send follow-up validates up to 1,024 user iovecs with the
  pinned `__copy_msghdr`/`import_iovec` error order and carries headers,
  uevent callback data and ACK echoes across segment boundaries and enforces
  the default send-buffer limit. Image `a2bce43f…` passes `xtask verify`;
  workspace job `a167d66d4f64` passes 2,337 tests, the enhanced live
  differential is `DIFF-PASS`, and matrix job `2b64e08d27d3` passes 20/20.
  Connected sockets and randomized autobind CRNG parity, general socket families/options, blocking
  waits, full skb/congestion behavior and the other SMP gates remain open;
  `smp` stays `recheck`. Evidence:
  `docs/evidence/smp-locking/netlink-scatter-20261231/`.
- The scattered-receive follow-up shares the importer, adds safe sink copies,
  and performs access_ok validation before queue removal while retaining
  mapped-page faults at copy time. Image `14180c09…` passes `xtask verify`;
  workspace job `04e9fa62bc1a` passes 2,341 tests, normal/overflow/copy-fault
  differentials are `DIFF-PASS`, and matrix job `3ba714bf1de7` passes 20/20.
  Connected sockets and randomized autobind CRNG parity, general socket families/options, blocking
  waits, full skb/congestion behavior and the other SMP gates remain open;
  `smp` stays `recheck`. Evidence:
  `docs/evidence/smp-locking/netlink-recv-20261231/`.
- The explicit-unicast follow-up queues raw user datagrams with sender port ID
  metadata and missing-peer errors within the bounded inline queue. Image
  `d0ad8610…` passes `xtask verify`; workspace job `3966be292cdc` passes 2,343
  tests, the exact 49-byte live payload comparison is `DIFF-PASS`, and matrix
  job `01a810268fea` passes 20/20. Larger user datagram storage, connected
  sockets, randomized autobind CRNG parity and the other SMP gates remain open; `smp` stays
  `recheck`. Evidence: `docs/evidence/smp-locking/netlink-unicast-20261231/`.
- The group-1 multicast follow-up adds sender/destination exclusion and
  preserves the unicast or kernel-input leg with source group metadata. Image
  `60d65248…` passes `xtask verify`; workspace job `64c84a69230e` passes 2,344
  tests, both raw payload comparisons are `DIFF-PASS`, and matrix job
  `cc11dfcd6b9f` passes 20/20 with one permitted PIT retry. Larger user
  datagram storage and randomized autobind CRNG parity and the other SMP gates remain open;
  `smp` stays `recheck`. Evidence:
  `docs/evidence/smp-locking/netlink-multicast-20261231/`.
- The connected-socket follow-up adds saved destination state, syscall-42
  routing, null-name destination lookup, disconnect reset, and connected-peer
  checks. Image `4e04cdeb…` passes `xtask verify`; workspace job `db292407d131`
  passes 2,346 tests, null-name/peer/disconnect differentials are `DIFF-PASS`,
  and matrix job `6e200fd9152b` passes 20/20. Larger user datagram storage,
  randomized autobind CRNG parity and the other SMP gates remain open; `smp` stays `recheck`.
  Evidence: `docs/evidence/smp-locking/netlink-connect-20261231/`.
- The earlier group-mask follow-up preserves the 32-bit bind mask and `ffs`
  source group metadata for unicast, multicast, combined masks, and connected
  destinations. Image `9c674eff…` passes `xtask verify`; workspace job
  `cb88cf35274c` passes 2,349 tests, and group-2/combined-mask live comparisons
  are `DIFF-PASS`. Matrix job `e7c76be79183` passed 20/20 (reg512 required one
  permitted PIT retry). Larger user datagram storage and randomized autobind CRNG
  parity and the other SMP gates remain open;
  `smp` stays `recheck`. Evidence:
  `docs/evidence/smp-locking/netlink-groups-20261231/`.
- The bounded autobind follow-up retries unique negative port IDs with safe
  wraparound, normalizes invalid public rover state, and preserves explicit-port
  `EADDRINUSE`. Image `853d27db…` passes `xtask verify`; workspace job
  `8edcbd94ca62` passes 2,354 tests; live autobind and the 49-byte unicast control
  are `DIFF-PASS`; matrix job `52bdd7b3213e` passes 20/20. This deterministic
  model does not close randomized CRNG parity, general task/TGID behavior, or SMP
  gates. Evidence: `docs/evidence/smp-locking/netlink-autobind-20261231/`.
- The getname follow-up adds syscall 51/52 routing and pinned local/peer address
  and user-length semantics. Image `f2b49b01…` passes `xtask verify`; workspace
  job `7bb66eb50504` passes 2,355 tests; the complete getname transcript and
  autobind unique-negative-port-ID comparison are `DIFF-PASS`; matrix job
  `a92caa618e22` passes 20/20. General socket/sysfs, large datagrams, randomized
  CRNG parity and other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-getname-20261231/`.
- The precedence-fixed membership/group-mask repair preserves all 32 bind bits and adds add/drop
  membership with idempotent retries and group-2 multicast. Image `1972f48b…`
  passes `xtask verify`; workspace job `86c9ef6810da` passes 2,357 tests; the
  complete membership transcript and prior autobind/getname controls are
  `DIFF-PASS`; matrix job `67d7ccbd1d13` passes 20/20. This corrects the earlier
  unknown-group-clearing interpretation. General socket/sysfs, large datagrams,
  randomized CRNG parity and other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-membership-20261231/`.
- The sendto follow-up adds syscall 44 single-buffer routing with `import_ubuf`
  and `move_addr_to_kernel` semantics. Image `9514a3e1…` passes `xtask verify`;
  workspace job `e46c05f61ce2` passes 2,357 tests; the complete sendto transcript
  and prior autobind/getname/membership controls are `DIFF-PASS`; matrix job
  `001263f9a8be` passes 20/20. Recvfrom, general socket/sysfs, large datagrams,
  randomized CRNG parity and other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-sendto-20261231/`.
- The recvfrom follow-up adds syscall 45 single-buffer receive with optional
  source-address copying through the shared `move_addr_to_user` helper. Image
  `87c0f74f…` passes `xtask verify`; workspace job `1e2db4c1965f` passes 2,357
  tests; the complete recvfrom transcript and prior sendto/getname/autobind/
  membership controls are `DIFF-PASS`; matrix job `f53b594e939f` passes 20/20.
  General socket/sysfs, large datagrams, randomized CRNG parity and other SMP
  gates remain open. Evidence: `docs/evidence/smp-locking/netlink-recvfrom-20261231/`.
- The owned-large-datagram follow-up adds fallible reference-counted storage and
  uses one owned image for send parsing, multicast, unicast, and ACK copies. Image
  `2c624772…` passes `xtask verify`; workspace job `059ba5188b8e` passes 2,359
  tests with no failures or ignored cases; the exact 4,096-byte live differential
  is `DIFF-PASS`; matrix job `c69009b5ee06` passes 20/20 with one attempt per boot.
  General socket/sysfs, large-allocation fallback/allocation-failure injection,
  randomized CRNG parity, listener RCU lifecycle, and other SMP gates remain open.
  Evidence: `docs/evidence/smp-locking/netlink-large-20261231/`.
- The `SO_ERROR` follow-up adds syscall 55 and positive, clear-on-read socket
  error reporting with pinned short-length and copy-fault ordering. Image
  `98483bb2…` passes `xtask verify`; final workspace job `69e7e6f55ce5` passes
  2,360 tests with no failures or ignored cases; the normalized live differential
  is `DIFF-PASS`; matrix job `bffc70f3cc82` passes 20/20. Other socket options,
  sysfs, allocation-failure injection, randomized CRNG parity, listener RCU
  lifecycle, and other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-so-error-20261231/`.
- The socket identity follow-up adds `SO_TYPE`, `SO_PROTOCOL`, and `SO_DOMAIN`
  reads from the existing netlink socket record through the shared getsockopt
  path. Image `ee387f96…` passes `xtask verify`; workspace job `c4aaee39248e`
  passes 2,361 tests with no failures or ignored cases; the combined normalized
  live differential is `DIFF-PASS`; matrix job `ec56035ba1ea` passes 20/20.
  Other socket options, sysfs, allocation-failure injection, randomized CRNG
  parity, listener RCU lifecycle, and other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-socket-identity-20261231/`.
- The `SO_OOBINLINE` follow-up adds a per-socket boolean with normalized set/get
  transitions through the shared getsockopt and setsockopt paths. Image
  `a148343b…` passes `xtask verify`; workspace job `013cebb067ba` passes 2,362
  tests with no failures or ignored cases; the combined normalized live
  differential is `DIFF-PASS`; matrix job `195211bff77d` passes 20/20. Other
  socket options, sysfs, allocation-failure injection, randomized CRNG parity,
  listener RCU lifecycle, and other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-oob-20261231/`.
- The reuse-option follow-up adds per-socket `SO_REUSEADDR` boolean state and
  pinned non-INET `SO_REUSEPORT` rejection, with a netlink collision control.
  Image `e9a1bcbf…` passes `xtask verify`; workspace job `cecec6e0a600` passes
  2,364 tests with no failures or ignored cases; the combined normalized live
  differential is `DIFF-PASS`; matrix job `fff59ded782b` passes 20/20. Other
  socket options, sysfs, allocation-failure injection, randomized CRNG parity,
  listener RCU lifecycle, and other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-reuse-20261231/`.
- The `SO_LINGER` follow-up adds the 8-byte ABI record, per-socket flag and
  jiffy timeout, pinned unsigned conversion/clamping, disable persistence, and
  variable-length get copies. Image `8d2d772f…` passes `xtask verify`; workspace
  job `31d2e6876cd6` passes 2,365 tests with no failures or ignored cases; the
  complete normalized differential is `DIFF-PASS`; matrix job `742887b264d2`
  passes 20/20. Other socket options, sysfs, allocation-failure injection,
  randomized CRNG parity, listener RCU lifecycle, and other SMP gates remain
  open. Evidence: `docs/evidence/smp-locking/netlink-linger-20261231/`.
- The boolean-flags follow-up adds independent `SO_BROADCAST` and `SO_KEEPALIVE`
  state with the pinned four-byte `valbool` normalization and shared get/set
  copy ordering. Image `5dee9e12…` passes `xtask verify`; workspace job
  `6e02d516a637` passes 2,368 tests with no failures or ignored cases; the
  complete normalized differential is `DIFF-PASS` at 4,578 bytes per side;
  matrix job `5d102f025210` passes 20/20. These are state-only claims: netlink
  broadcast delivery, keepalive timers, other socket options, sysfs,
  allocation-failure injection, randomized CRNG parity, listener RCU lifecycle,
  and other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-flags-20261231/`.
- The low-water-mark follow-up adds `SO_RCVLOWAT` state with pinned negative to
  `INT_MAX` and zero to `1` normalization, plus constant `SO_SNDLOWAT` reads and
  `ENOPROTOOPT` set rejection. Image `8b11561b…` passes `xtask verify`; workspace
  job `a539dc2b28cd` passes 2,369 tests with no failures or ignored cases; the
  complete normalized differential is `DIFF-PASS` at 5,413 bytes per side.
  Matrix job `212266cf25e7` passed 20/20 with one attempt per boot. Receive-queue
  capacity, send-queue
  behavior, other socket options, sysfs, allocation-failure injection,
  randomized CRNG parity, listener RCU lifecycle, and other SMP gates remain
  open. Evidence: `docs/evidence/smp-locking/netlink-lowat-20261231/`.
- The misc-flags follow-up adds independent `SO_DONTROUTE` and `SO_NO_CHECK`
  state with the pinned four-byte `valbool` normalization and shared get/set
  copy ordering. Image `bfa97c4e…` passes `xtask verify`; workspace job
  `a97f19b050c5` passes 2,370 tests with no failures or ignored cases; the
  complete normalized differential is `DIFF-PASS` at 6,583 bytes per side.
  Matrix job `26bcea1521e5` passed 20/20 with one attempt per boot. The pinned
  `SO_DONTROUTE` branch also
  calls `sk_dst_reset`; no netlink destination-cache producer was found in the
  pinned netlink path, and route-cache behavior for other families remains
  open. Other socket options, sysfs, allocation-failure injection, randomized
  CRNG parity, listener RCU lifecycle, and other SMP gates remain open.
  Evidence: `docs/evidence/smp-locking/netlink-misc-20261231/`.
- The `SO_BSDCOMPAT` follow-up implements the pinned empty set branch and zeroed
  four-byte get result through the shared adapter, including short/bad-pointer
  and prefix-copy controls. Image `4cb3ab42e…` passes `xtask verify`; fresh
  workspace job `c8f9f6e4c499` passes 2,371 tests with no failures or ignored
  cases; the complete normalized differential is `DIFF-PASS` at 7,444 bytes per
  side. Corrected matrix job `83f4d0b70d31` passed 20/20 with one attempt per boot.
  `SO_PRIORITY`/`SO_DEBUG` bounded initial-credential paths are verified by a
  fresh unchanged probe on image `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`
  (1008 bytes per side; see `docs/evidence/smp-locking/priority-current-20270101/`).
  Real unprivileged current-task transitions, user-namespace creation/mapping,
  exec credential changes, LSM/audit effects, and general socket/SMP gates remain
  open. Evidence: `docs/evidence/smp-locking/netlink-bsdcompat-20261231/`.
- The `SO_SNDBUF` follow-up adds per-socket send-buffer and user-lock state,
  pinned initial-`wmem_max` normalization, and the live send-limit check. Image
  `34318890…` passes `xtask verify`; the complete normalized differential is
  `DIFF-PASS` at 8,661 bytes per side, including the small-buffer `EMSGSIZE`
  and raised-buffer successful receive controls. Workspace job `19db0c771fe4`
  passed 2,372 tests with no failures or ignored cases; matrix job `0de21b121ea6`
  passed 20/20 with one attempt per boot. Runtime netns sysctl mutation,
  write-space wakeup behavior, `SO_RCVBUF`, force variants, and other socket/SMP
  gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-sndbuf-20261231/`.
- The `SO_PEEK_OFF` follow-up implements the pinned netlink `EOPNOTSUPP` result
  and common set-import/get-error ordering. Image `1bd6a53d…` passes `xtask
  verify`; the complete normalized differential is `DIFF-PASS` at 9,208 bytes
  per side. Workspace job `d4a607dd6e04` passed 2,373 tests with no failures or
  ignored cases; matrix job `e5544969a4a4` passed 20/20 with one attempt per boot.
  Peek-offset support for
  families with a real callback and other
  socket/SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-peekoff-20261231/`.
- The `SO_ACCEPTCONN` follow-up adds the pinned socket state field and evaluates
  the option against `TCP_LISTEN`; sets retain `ENOPROTOOPT` after common import.
  Image `da9837e9…` passes `xtask verify`; the complete normalized differential
  is `DIFF-PASS` at 9,555 bytes per side. Workspace job `6a35b8822854` passed
  2,374 tests with no failures or ignored cases; matrix job `2896e210b31c`
  passed 20/20 with one attempt per boot. A real listen/accept path and other
  socket/SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-acceptconn-20261231/`.
- The SCM follow-up adds `SO_PASSCRED` boolean state and rejects PIDFD/rights for
  netlink with `EOPNOTSUPP`. Image `4eec840a…` passes `xtask verify`; the complete
  normalized differential is `DIFF-PASS` at 10,575 bytes per side. Workspace job
  `772fca25463f` passed 2,375 tests with no failures or ignored cases; matrix job
  `11f772e37c5c` passed 20/20 with one attempt per boot. Ancillary
  `SCM_CREDENTIALS` delivery, AF_UNIX pidfd/rights support, and other socket/SMP
  gates remain open. Evidence: `docs/evidence/smp-locking/netlink-scm-20261231/`.
- The `SO_MAX_PACING_RATE` follow-up adds per-socket rate/status state, the
  pinned 64-bit set import, and length-dependent 64-bit or clamped 32-bit gets.
  Image `a569237f…` passes `xtask verify`; the complete normalized differential
  is `DIFF-PASS` at 11,728 bytes per side. Workspace job `553a8da3ff73` passed
  2,376 tests with no failures or ignored cases; matrix job `7c10e20a2ad8` is
  passed 20/20 with one attempt per boot. qdisc/FQ packet scheduling and other
  socket/SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-pacing-20261231/`.
- The `NETLINK_LIST_MEMBERSHIPS` follow-up adds separate `ngroups` state and the
  pinned one-word list snapshot, including short-buffer and required-length
  fault behavior and failure-side publication on invalid membership or bind.
  Image `60712cfb…` passes `xtask verify`; workspace job `b7c764bf7265` passed
  2,378 tests with no failures or ignored cases; the complete live differential
  is `DIFF-PASS` at 794 bytes per side. Matrix job `a66b159e2fa0` passed 20/20
  with one permitted `flag512` PIT retry. Other socket options, sysfs, allocation failure, listener
  RCU lifecycle, and the other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-list-20261231/`.
- The `NETLINK_CAP_ACK` follow-up adds per-socket boolean state/get and caps
  error ACKs with `NLM_F_CAPPED`, preserving short-length and data-fault
  write-back behavior. Image `dac90fee…` passes `xtask verify`; workspace job
  `2842cb2b5763` passed 2,380 tests with no failures or ignored cases; the
  complete live differential is `DIFF-PASS` at 811 bytes per side. Matrix job
  `4e84855d8fe0` passed 20/20 with no retries. EXT_ACK TLVs, other socket
  options, sysfs, allocation failure, listener RCU lifecycle, and the other SMP
  gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-cap-ack-20261231/`.
- The bounded `NETLINK_EXT_ACK` follow-up adds per-socket EXT_ACK state and the
  pinned oversized-uevent `uevent message too big` TLV, including CAP_ACK
  interaction and non-aligned request padding. Image `ab13d11c…` passes
  `xtask verify`; workspace job `8d10d3495ad8` passed 2,382 tests with no
  failures or ignored cases; the complete four-scenario differential is
  `DIFF-PASS` at 1,517 bytes per side. Matrix job `c6f42b59dc15` passed 20/20
  with no retries. Other extended-error producers, other socket options, sysfs,
  allocation failure, listener RCU lifecycle, and the other SMP gates remain
  open. Evidence: `docs/evidence/smp-locking/netlink-ext-ack-20261231/`.
- The bounded `NETLINK_NO_ENOBUFS` follow-up adds per-socket flag state and
  the pinned first-transition queue-overflow error/congestion rules through
  the existing listener caller. Image `ba341b4c…` passes `xtask verify`;
  final workspace job `b9b547831906` passed 2,387 tests with no failures or
  ignored cases, and the complete live differential is `DIFF-PASS` at 1,617
  bytes per side. Matrix rerun `99097cc7f767` passed 20/20 (one `reg256` PIT
  retry); the first failure is archived. Exact `sk_rcvbuf`/truesize accounting,
  general unicast and ACK overflow,
  broadcast-send-error returns, blocking waits, listener RCU lifecycle, and
  the other SMP gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-no-enobufs-20261231/`.
- The bounded `SO_RXQ_OVFL` follow-up adds per-socket boolean state and generic
  set/get routing with pinned `valbool`, short-length, and fault behavior. Image
  `933c6534…` passes `xtask verify`; workspace job `c31e78546d28` and a full
  release workspace run each passed 2,388 tests, and the complete live
  differential is `DIFF-PASS` at 542 bytes per side. The first matrix
  `ccb1e6dd5c08` failed with a transient `flag2048` capture gap; rerun
  `cf888395b975` passed 20/20 with no retries. Overflow ancillary delivery and
  the other gates remain open. Evidence:
  `docs/evidence/smp-locking/netlink-rxq-ovfl-20261231/`.
- The bounded `SO_WIFI_STATUS` follow-up adds per-socket boolean state and
  generic set/get routing with pinned `valbool`, short-length, and fault
  behavior. Workspace job `1dfbb1532c1e` passed 2,389 tests with no failures or
  ignored cases; the preserved pre-change differential is intentionally
  `DIFF-FAIL`. Image `6dcd4c1d…` passes `xtask verify`; a full release workspace
  run also passed 2,389 tests, and the complete live differential is `DIFF-PASS`
  at 548 bytes per side. Matrix job `a8529499c8d5` passed 20/20 with no retries.
  WiFi-status ancillary delivery and the other gates remain open. Evidence: `docs/evidence/smp-locking/netlink-wifi-status-20261231/`.
- The bounded `SO_NOFCS` follow-up adds per-socket boolean state and generic
  set/get routing with pinned `valbool`, short-length, and fault behavior.
  Workspace job `7c643b17e8cc` passed 2,390 tests with no failures or ignored
  cases; the preserved pre-change differential is intentionally `DIFF-FAIL`.
  Image `305fe2c0…` passes `xtask verify`; a full release workspace run also
  passed 2,390 tests, and the complete live differential is `DIFF-PASS` at 536
  bytes per side. Matrix job `00c495a58677` passed 20/20 with no retries. FCS
  behavior and the other gates remain open.
  Evidence: `docs/evidence/smp-locking/netlink-nofcs-20261231/`.
- The bounded `SO_RCVMARK` follow-up adds per-socket boolean state and generic
  set/get routing with pinned `valbool`, short-length, and fault behavior.
  Workspace job `b4b712f89b37` passed 2,391 tests with no failures or ignored
  cases; the preserved pre-change differential is intentionally `DIFF-FAIL`.
  Image `328130197e53…` passes `xtask verify`; the complete live differential
  is `DIFF-PASS` at 540 bytes per side. Matrix job `3f48ba6866e6` passed 20/20
  with no retries. Mark behavior and the other gates remain open.
  Evidence: `docs/evidence/smp-locking/netlink-rcvmark-20261231/`.
- The bounded `SO_RCVPRIORITY` follow-up adds per-socket boolean state and generic
  set/get routing with pinned `valbool`, short-length, and fault behavior.
  Focused net-core tests pass 67/67 in debug and release; workspace job
  `d15e78036587` passed 2,392 tests with no failures or ignored cases. The
  preserved pre-change differential is intentionally `DIFF-FAIL`. Image
  `a9e4fa9c…` passes `xtask verify`; the complete live differential is
  `DIFF-PASS` at 548 bytes per side. Matrix job `6273ee71f5d8` passed 20/20 with
  no retries. The AF_NETLINK priority/CMSG probe passes with RECV_LEN=0 and no CMSG on both sides; generic ancillary priority delivery for other protocol families remains open. See `docs/evidence/smp-locking/priority-cmsg-20270101/` and `docs/evidence/smp-locking/rcvpriority-current-20270101/`.
  Evidence: `docs/evidence/smp-locking/netlink-rcvpriority-20261231/`.
- The bounded `SO_BUF_LOCK` follow-up updates the existing `userlocks` bitmask
  with the pinned two-bit mask and generic set/get routing. Focused net-core
  tests pass 68/68 in debug and release; workspace job `a581ed44b2c2` passed
  2,393 tests with no failures or ignored cases. The preserved pre-change
  differential is intentionally `DIFF-FAIL`. Image `f5ff05fa…` passes
  `xtask verify`; the complete live differential is `DIFF-PASS` at 980 bytes per
  side. Matrix job `8e66facea7db` passed 20/20 with no retries. Buffer-lock
  enforcement, other `sk_userlocks` producers, and protocol-specific lock bits
  remain open, along with the other gates.
  Evidence: `docs/evidence/smp-locking/netlink-buflock-20261231/`.
- The bounded `SO_LOCK_FILTER` follow-up adds per-socket flag state and the
  pinned locked-transition `EPERM` rule with generic set/get routing. Focused
  net-core tests pass 69/69 in debug and release; workspace job `ea9d47043646`
  passed 2,394 tests with no failures or ignored cases. The preserved pre-change
  differential is intentionally `DIFF-FAIL`. Image `d6105e25…` passes
  `xtask verify`; the complete live differential is `DIFF-PASS` at 666 bytes per
  side. Matrix job `0173c4e45e68` passed 20/20 with no retries. Filter
  attachment, detachment, and their locking effects remain open.
  Evidence: `docs/evidence/smp-locking/netlink-lockfilter-20261231/`.
- The bounded `SO_SELECT_ERR_QUEUE` follow-up adds per-socket flag state and
  generic set/get routing with pinned `valbool`, short-length, and fault
  behavior. Focused net-core tests pass 70/70 in debug and release; workspace
  job `b84a22c6e999` passed 2,395 tests with no failures or ignored cases. The
  preserved pre-change differential is intentionally `DIFF-FAIL`. Image
  `464faadbc259…` passes `xtask verify`; the complete live differential is
  `DIFF-PASS` at 619 bytes per side. Matrix job `51c2c3136872` passed 20/20
  with no retries. Error-queue selection, delivery, and `EPOLLPRI` remain open,
  along with the other gates. Evidence:
  `docs/evidence/smp-locking/netlink-selecterr-20261231/`.
- The bounded `SO_TIMESTAMP`/`SO_TIMESTAMPNS` follow-up adds four old/new
  per-socket flag states and generic set/get routing with the pinned helper and
  get predicates. Focused net-core tests pass 71/71 in debug and release;
  workspace job `cf895a73034c` passed 2,396 tests with no failures or ignored
  cases. The preserved pre-change differential is intentionally `DIFF-FAIL`.
  Image `644de867ac90…` passes `xtask verify`; the complete live differential is
  `DIFF-PASS` at 4,281 bytes per side. Matrix job `ac64910687cc` passed 20/20
  with no retries. Global timestamp enablement, `SO_TIMESTAMPING` records and
  PHC binding, timestamp generation, and ancillary delivery remain open, along
  with the other gates. Evidence:
  `docs/evidence/smp-locking/netlink-timestamps-20261231/`.
- The bounded `SO_INCOMING_CPU` follow-up adds signed per-socket state and
  generic set/get routing with the pinned no-callback direct store and default.
  Focused net-core tests pass 72/72 in debug and release; workspace job
  `f2a57df3f18e` passed 2,397 tests with no failures or ignored cases. The
  preserved pre-change differential is intentionally `DIFF-FAIL`. Image
  `8d1c201e3997…` passes `xtask verify`; the complete live differential is
  `DIFF-PASS` at 658 bytes per side. Matrix job `f6aee4098b02` passed 20/20
  with no retries. Reuseport accounting and CPU selection/scheduling for
  families with a reuseport callback remain open, along with the other gates.
  Evidence: `docs/evidence/smp-locking/netlink-incoming-cpu-20261231/`.
- The bounded `SO_PEERNAME` follow-up adds the peer-address result and dedicated
  getsockopt routing with the pinned 12-byte length limit and fault ordering.
  Focused net-core tests pass 73/73 in debug and release; workspace job
  `1f6116e446a0` passed 2,398 tests with no failures or ignored cases. The
  preserved pre-change differential is intentionally `DIFF-FAIL`. Image
  `954f61fede7f…` passes `xtask verify`; the complete live differential is
  `DIFF-PASS` at 648 bytes per side. Matrix job `56042293decb` passed 20/20
  with no retries. LSM/security hooks, other socket families, and general
  socket behavior remain open, along with the other gates. Evidence:
  `docs/evidence/smp-locking/netlink-peername-20261231/`.
- The bounded `SO_ZEROCOPY`/`SO_TXREHASH` follow-up adds the pinned
  AF_NETLINK unsupported-family get/set results and common option-import
  routing. Focused net-core tests pass 74/74 in debug and release; the
  workspace exercise passed 2,399 tests with no failures or ignored cases.
  Image `fc4f89599c17…` passes `xtask verify`; the complete live differential
  is `DIFF-PASS` at 1,207 bytes per side, and the pinned-QEMU matrix passed
  20/20 with no retries. The original incorrect `T_BAD_GET` expectation is
  retained beside the corrected `-95` derivation. Real zerocopy, TCP
  retransmit, other socket families, and the other gates remain open.
  Evidence: `docs/evidence/smp-locking/netlink-unsupported-options-20261231/`.
- The bounded `SO_RESERVE_MEM` follow-up adds the pinned AF_NETLINK
  unsupported-family get/set results and common option-import routing.
  Focused net-core tests pass 75/75 in debug and release; the workspace
  exercise passed 2,400 tests with no failures or ignored cases. Image
  `0357d5024905…` passes `xtask verify`; the complete live differential is
  `DIFF-PASS` at 841 bytes per side, and the pinned-QEMU matrix passed 20/20
  with no retries. Real reserved-memory accounting, memcg charging, page
  rounding, and TCP behavior remain open.
  Evidence: `docs/evidence/smp-locking/netlink-reserve-mem-20261231/`.
- The bounded `SO_PASSSEC` follow-up adds the per-socket `sk_scm_security`
  boolean and pinned `valbool` get/set routing. Focused net-core tests pass
  76/76 in debug and release; the workspace exercise passed 2,401 tests with
  no failures or ignored cases. Image `a47feb46f45b…` passes `xtask verify`;
  the complete live differential is `DIFF-PASS` at 704 bytes per side, and
  the pinned-QEMU matrix passed 20/20 with no retries. LSM/security hooks and
  SCM_SECURITY ancillary delivery remain open.
  Evidence: `docs/evidence/smp-locking/netlink-passsec-20261231/`.
- The bounded `SO_BUSY_POLL` follow-up adds the per-socket `sk_ll_usec` value
  and pinned nonnegative get/set routing. Focused net-core tests pass 77/77 in
  debug and release; the workspace exercise passed 2,402 tests with no
  failures or ignored cases. Image `3299b40abb97…` passes `xtask verify`; the
  complete live differential is `DIFF-PASS` at 840 bytes per side, and the
  pinned-QEMU matrix passed 20/20 with no retries. Runtime netns sysctl
  mutation and actual busy-poll scheduling remain open, as do
  `SO_PREFER_BUSY_POLL` and `SO_BUSY_POLL_BUDGET` capability rules.
  Evidence: `docs/evidence/smp-locking/netlink-busypoll-20261231/`.
- The bounded `SO_CNX_ADVICE` follow-up adds the pinned AF_NETLINK no-op set
  routing, with the zero-initialized txhash/destination-cache proof and a
  neighboring busy-poll control. Focused net-core tests pass 78/78 in debug
  and release; the workspace exercise passed 2,403 tests with no failures or
  ignored cases. Image `ed3bd4be3599…` passes `xtask verify`; the complete
  live differential is `DIFF-PASS` at 343 bytes per side, and the pinned-QEMU
  matrix passed 20/20 with no retries. Route-cache and txhash behavior for
  other families remain open.
  Evidence: `docs/evidence/smp-locking/netlink-cnx-advice-20261231/`.
- The bounded `SO_DEVMEM_DONTNEED` follow-up adds the pinned AF_NETLINK
  non-TCP `EBADF` result and common import ordering. Focused net-core tests
  pass 79/79 in debug and release; the workspace exercise passed 2,404 tests
  with no failures or ignored cases. Image `5fb467368cf8…` passes
  `xtask verify`; the complete live differential is `DIFF-PASS` at 285 bytes
  per side, and the pinned-QEMU matrix passed 20/20 with no retries. TCP token
  allocation, dmabuf fragment processing, and other socket families remain
  open.
  Evidence: `docs/evidence/smp-locking/netlink-devmem-dontneed-20261231/`.
- The bounded `SO_INCOMING_NAPI_ID` follow-up adds the producer-free zero
  default and post-import `ENOPROTOOPT` set routing. Focused net-core tests
  pass 80/80 in debug and release; the workspace exercise passed 2,405 tests
  with no failures or ignored cases. Image `43d2512d9f4e…` passes
  `xtask verify`; the complete live differential is `DIFF-PASS` at 498 bytes
  per side, and the pinned-QEMU matrix passed 20/20 with no retries. Runtime
  NAPI assignment and other socket families remain open.
  Evidence: `docs/evidence/smp-locking/netlink-incoming-napi-20261231/`.
- The bounded `SO_DEVMEM_LINEAR`/`SO_DEVMEM_DMABUF` follow-up adds the pinned
  unsupported-option results and common import ordering. Focused net-core tests
  pass 81/81 in debug and release; the workspace exercise passed 2,406 tests
  with no failures or ignored cases. Image `7aacb8bc9397…` passes
  `xtask verify`; the complete live differential is `DIFF-PASS` at 363 bytes
  per side, and the pinned-QEMU matrix passed 20/20 with no retries. Actual
  dmabuf/linear operations remain open.
  Evidence: `docs/evidence/smp-locking/netlink-devmem-unsupported-20261231/`.
- `SO_RCVTIMEO`/`SO_SNDTIMEO` native 16-byte get/set and the negative-second
  zero transition are implemented through the live syscall adapter. The fresh
  unchanged-probe differential on image `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`
  passes 1114 bytes per side, including the current-task `init`/PID 1 warning
  and rate-limited path. Evidence:
  `docs/evidence/smp-locking/timeout-current-20270101/`. General socket families,
  credential/user-namespace producers, listener/RCU behavior, and other SMP and
  foundation gates remain open.
- The PCI uevent unit captures normal-header subsystem IDs after the BARs and
  attaches the final record after header fixups, then emits class/ID/subsystem/
  slot/MODALIAS variables through the live kobject path. Image `d56f5c5d…`
  passes workspace 2,277 tests and matrix `f50842f1d6ce` 20/20. Bridge/
  CardBus/IOV, CPU/auxiliary and multi-ID ACPI/OF MODALIAS, general socket/
  sysfs and full RCU/IRQ/online gates remain open; `smp` stays `recheck`.
  Evidence: `docs/evidence/smp-locking/pci-uevent-20261230/`.
- PCI config error-response follow-ups: the bounded `PCI_COMMAND` decode-error
  path is verified on image `adc4d57a…`; `find_cap` status and capability-pointer
  error handling is verified on image `71b7c6f7…` with workspace job
  `45620a075eb8` (2,486 tests). Final Q35 matrix job `8f94a87791f3` passed
  20/20 with one `flag4096` PIT retry.
  The `pci_fixup_video` command/ROM error path is verified on image `4133e204…`
  with workspace job `ef63321e3abf` (2,486 tests) and final Q35 matrix job
  `b33ff94ed313` (20/20, no retries). The `pcibios_allocate_dev_resources`
  command/ROM variant is verified on image `44c5f8a6…` with workspace job
  `8fe6ce9bb5f6` (2,486 tests) and final Q35 matrix job `08885810510c` (20/20,
  no retries). The legacy IDE progif error path is verified on image `3e5c5bb9…`
  with workspace job `c29070edc7c6` (2,486 tests) and final Q35 matrix job
  `f15cf810493c` (20/20, no retries). The no-IOV resource layout and
  `quirk_io_region` read-error path are verified on image `5cacbff8…` with
  workspace job `7be440abbf4c` (2,487 tests) and final Q35 matrix job
  `7eca743643ff` (20/20, no retries). The PIIX4 devres read-error path is
  verified on image `292b8297…` with workspace job `f7c192fea3eb` (2,487 tests)
  and final Q35 matrix job `1a5d22ae8803` (20/20, no retries). The PIIX4
  `res_a` read-error path is verified on image `6886ca01…` with workspace job
  `65479d20c949` (2,487 tests) and final Q35 matrix job `3be976c40c3f`
  (20/20, no retries). The registered ICH7-ICH10 ACPI/GPIO and generic-decode
  read-error paths are verified on image `db17ccbd…` with workspace job
  `e4e18b1a438f` (2,487 tests) and final Q35 matrix job `e19958b68157`
  (20/20, no retries). The bounded ICH4/ICH6 LPC declaration and decoder
  paths are verified on image `41f62422…` with workspace job `2c5c102dfb32`
  (2,487 tests) and final Q35 matrix job `b219aa5c9df4` (20/20, no retries).
  The bounded ALI M7101 LPC declaration is verified on image `7df711f0…` with
  workspace job `21a1daf9c3da` (2,487 tests) and final Q35 matrix job
  `caeb0dd56909` (20/20, no retries). The bounded VIA VT82C586 LPC declaration
  is verified on image `37e6e33d…` with workspace job `5f570cf6cc95` (2,487
  tests) and final Q35 matrix job `bad3ef7d63de` (20/20, no retries). The bounded
  VIA VT82C686 LPC declaration is verified on image `5f8d1204…` with workspace
  job `441995c4f950` (2,487 tests) and final Q35 matrix job `eac35b700c08`
  (20/20, no retries). The bounded VIA VT8235 LPC declaration is verified on
  image `10cf69ef…` with workspace job `08ab31924c1c` (2,487 tests) and final
  Q35 matrix job `c03a37028cb5` (20/20, no retries). The bounded VIA VT8237
  final-fixup operation is verified on image `a3170006…` with workspace job
  `98dac8d4f285` (2,501 tests) and final Q35 matrix job `d9da6664ff95`
  (20/20, no retries). Its controlled reference boot and host regressions cover
  the clear-bit print/write, already-set no-op, and read-error response; the
  golden-topology Rust VM differential and RESUME_EARLY declaration remain open.
  Other ICH variants and
  header fixups (including Asus SMBus) and other configuration/header paths
  remain open; `smp` stays `recheck`. Evidence:
  `docs/evidence/smp-locking/pci-command-error-20261231/`,
  `docs/evidence/smp-locking/pci-capability-error-20261231/`,
  `docs/evidence/smp-locking/pci-video-error-20261231/`,
  `docs/evidence/smp-locking/pci-alloc-error-20261231/`,
  `docs/evidence/smp-locking/pci-ide-error-20261231/`,
  `docs/evidence/smp-locking/pci-quirk-error-20261231/`,
  `docs/evidence/smp-locking/pci-piix4-error-20261231/`,
  `docs/evidence/smp-locking/pci-piix4-res-a-error-20261231/`,
  `docs/evidence/smp-locking/pci-ich-error-20261231/`,
  `docs/evidence/smp-locking/pci-ich4-ich6-20261231/`,
  `docs/evidence/smp-locking/pci-ali7101-20261231/`,
  `docs/evidence/smp-locking/pci-via82c586-20261231/`,
  `docs/evidence/smp-locking/pci-via82c686-20261231/`,
  `docs/evidence/smp-locking/pci-vt8235-20261231/`, and
  `docs/evidence/smp-locking/pci-vt8237-20261231/`.
- The F21 follow-up clears the architecture online mask inside the owner walk,
  before RCU reporting and the device-core offline commit; a later teardown
  error leaves it cleared without publishing the device flag.  The pre-fix
  uevent counterexample observed `0b11` instead of `0b01`.  Final workspace
  passes 2,251 tests; build job `4db9bf157398` produced image `5acd5c0e…`, and
  matrix job `0125d765043e` passes 20/20.  Running remove/reinsert masks and
  messages match.  Full online/IRQ handoff, netlink uevent, permanent RCU
  production, early removal, and ACPI enable-fail remain open; `smp` stays
  `recheck`.  Evidence: `docs/evidence/smp-locking/f21-online-order-20261230/`.
- The device-offline unit routes CPU removal through `device_offline()` and the
  production RCU owner, adds disabled/child checks and offline/online
  publication, and preserves device-core errnos.  Final workspace `RUN.log.gz`
  passes 2,251 tests; build job `911f4c37f2d4` produced image `b200c5ad…`, and
  matrix job `a9d7c5525954` passes 20/20.  Running remove/reinsert masks and
  messages match.  F21 mask ordering, full uevent/online/RCU paths, early
  removal, and ACPI enable-fail remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/device-offline-20261230/`.
- The `_PDC` candidate corrects the x86 vendor gate to Intel/Centaur and
  shares the raw capability-bit computation with focused regressions.  Its
  workspace job `cbd6db3ee1eb` passes 2,202 tests, and payload matrix job
  `6688012c89c5` passes 20/20 DIFF-PASS on image `f49da826…` (one permitted
  `flag512` PIT retry).  Idle override, namespace walking, full feature-word/
  Xen handling, the missing-selected-MADT UP/MPS fallback, and production
  outgoing-CPU RCU remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/pdc-vendor-20261230/`.
- The idle-override candidate implements the pinned enum values, ordered early
  parsing, poll state, and `_PDC`/`_CST` consumers.  Workspace job
  `14f5f39d5580` passes 2,206 tests, release ACPI tests pass 273, six pinned
  early-diagnostic differentials pass, and payload matrix job `4706c947725f`
  passes 20/20 DIFF-PASS on image `5dc8322…` (one permitted `reg512` PIT
  retry).  Actual idle-routine selection, scheduler poll execution, full
  feature/Xen handling,
  missing-MADT fallback, and production RCU remain open; `smp` stays `recheck`.
  Evidence: `docs/evidence/smp-locking/idle-override-20261230/`.
- The `next_arg` candidate implements quote/whitespace tokenization and
  hyphen/underscore name matching.  Its independent C oracle matches 18 forms;
  workspace job `cbfb076cf69a` passes 2,210 tests, release tests pass 277, eight
  pinned early differentials pass, and matrix job `39ca5fa002c1` passes 20/20
  on image `99f25c6…` with all boots on attempt 1.  Other early consumers,
  actual idle execution, full feature/Xen handling, missing-MADT fallback, and
  production RCU remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/next-arg-20261230/`.
- Early-option integration moves `iommu` and `swiotlb` handling into the
  ordered early pass and shares `find_param` across all five early callers.
  Workspace job `01bf1b942b12` passes 2,211 tests, release tests pass 278, 11
  final early-option controls pass, and matrix job `dc1542a63b89` passes 20/20
  on image `dab1dd5b…` with all boots on attempt 1.  The B-39-1 iommu gate,
  actual idle execution, full feature/Xen handling, missing-MADT fallback, and
  production RCU remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/early-options-20261230/`.
- Local commit `297d7e69` adds the pinned floating-pointer/MPC layouts and
  uses the floating-pointer parser in the live scan.  Workspace job
  `ef4aa624017f` passes 2,215 tests, release tests pass 4, and matrix job
  `04de7cf77ab5` passes 20/20 on image `095f921e…` with all boots on attempt
  1.  Early/late MPC integration, malformed-MPC parity, the missing-selected-
  MADT UP/MPS fallback, and production RCU remain open; `smp` stays `recheck`.
  Evidence: `docs/evidence/smp-locking/mps-parser-20261230/`.
- Early MPS integration moves the silent early MADT transition to
  `setup.c:1198` and adds the early MPC header caller at `setup.c:1199`.
  Workspace job `1223a5c93794` passes 2,215 tests, release tests pass 4, and
  matrix job `605058075588` passes 20/20 on image `03dd1a9f…` with all boots
  on attempt 1.  The normal control and missing-instance MPS-header
  differential pass; the late UP/MPS fallback, repeated warnings, malformed-
  MPC parity, and production RCU remain open.  Evidence:
  `docs/evidence/smp-locking/mps-early-20261230/`.
- The partial late MPS/UP candidate clears MPS on a missing selected MADT,
  reuses early boot-APIC registration, selects one-CPU topology, and performs
  the IRQ2 cascade request.  Workspace job `f7696ca3fac2` passes 2,215 tests,
  release tests pass 4, and normal matrix job `e3f2b75d2fcc` passes 20/20 on
  image `0331dff4…` with all boots on attempt 1.  The missing-instance control
  still stops at fixed four-CPU boot-window geometry and PIC/virtual-wire
  gates; repeated warnings, late MPC entries, malformed-MPC parity, and
  production RCU remain open.  Evidence:
  `docs/evidence/smp-locking/mps-late-20261230/`.
- The late-MPC candidate connects valid entries through the real
  late caller and handles the no-IO-APIC ACPI-LAPIC/MPS path, including live
  MPS IRQ/PnP/request state.  Workspace job `2c0138d6fc7c` passes 2,232 tests,
  and normal matrix job `f6a86c918480` passes 20/20 on the first attempt for
  all eight boots on image `e147c9e1…`.  Malformed MPC paths beyond tested default/no-IRQ cases,
  repeated warnings, hot-add/RCU/uevent, and the other SMP gates remain open;
  `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/late-mpc-20261230/`.
- Local commit `e551e6f2` adds independent `WARN_ON_ONCE` state and the real
  missing-MADT second LAPIC/boot-APIC registration.  Final
  workspace job `ba4307754bca` passes 2,234 tests, and matrix job `5690d58c78d0`
  passes 20/20 on image `7044a554…` with all eight boots on attempt 1.  Stable
  warning identities and once-only state are verified; full C warning stack/
  register dumps, malformed MPC paths beyond tested default/no-IRQ cases, hot-add/RCU/uevent, and
  the other SMP gates remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/repeated-warnings-20261230/`.
- Local commit `7c8f8613` implements the late-MPC unknown-entry dump, formats
  the validated full table, and stops after the dump through the real late caller.  Workspace job
  `f24adde8b1b9` passes 2,236 tests, and matrix job `8ae9866bc59f` passes 20/20
  on image `f64f3108…` with all eight boots on attempt 1.  The four-vCPU
  reference and Rust probes emit the same 13 rows and reach orderly shutdown.
  A later offset-88 mid-table probe also matches 13 dump rows and 14 key
  observations on image `68a6722b…`; see `mpc-unknown-20261230/middle-entry/`.
  Malformed MPC paths beyond the tested default/no-IRQ cases, full warning
  stack/register dumps, hot-add/RCU/uevent, and the other SMP gates remain open;
  `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/mpc-unknown-20261230/`.
- Local commit `356a0eb3` implements the default-MPS/no-IRQ unit and derives CPU,
  bus, IO-APIC, IRQ, ELCR, and SCI state through the live callers.  Final build job `02bc7131d53f` verified image
  `36b3bdf0…`; `workspace9.log.gz` passed 2,242 tests.  Final matrix job
  `b0ce23ba22df` passed 20/20 on all eight boots.  Type-1/3/4/5/6/7, no-IRQ,
  and normal controls match the reference sequences and shut down; type 2
  remains an observed mismatch, and malformed MPC extents, full warning traces,
  hot-add/RCU/uevent, and other SMP gates remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/mpc-default-20261230/`.
- Local commit `a058869b` adds `parse_mapped` for
  declarations below the 44-byte fixed header, preserves declared-length
  checksum/entry bounds in both live callers, and gates the timer/vector path
  on the pinned zero-IO-APIC early return.  Build job `8c8c8899cc81` verified
  image `12c7a6de…`; fresh workspace job `043a30a964dd` passed 2,244 tests, the
  short and normal probes shut down, and matrix job `a74111bb86d9` passed 20/20.
  Type 2, other malformed extents, full warning traces, hot-add/RCU/uevent,
  and the other SMP gates remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/mpc-short-20261230/`.
- Local commit `ae87268d` reads the live vector-parent cfg in the timer
  path and fails explicitly when IRQ0 has no allocated cfg.  Final build
  `db7dea67c99a` produced image `abc3e4a8…`; workspace `1a852f258300` passed
  2,244 tests, the normal control shut down, and matrix `3015029dbb86` passed
  20/20.  The pinned reference still has its raw NULL dereference, so the
  external type-2 mismatch and other SMP gates remain open; `smp` stays
  `recheck`.  Evidence: `docs/evidence/smp-locking/type2-cfg-20261230/`.
- Local commit `f657ad36` uses a side-effect-free strict preflight
  before a bounded C-mapped fallback for truncated known entries.  Final build
  `ef2e4b44cfd3` produced image `2aa7e4f9…`; workspace `35d5fddea457` passed
  2,246 tests, matrix `56ce9e17e48c` passed 20/20, and the 40-byte, six extent,
  and normal controls match.  A later Q35 page-boundary relocation also matches
  20 selected observations; non-Q35 mappings and the other SMP gates remain
  open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/mpc-extents-20261230/`.
- Local commit `2cd7fc45` derives clamped counts and live domain widths,
  distinguishes virtual-wire modes, clears `nr_ioapics` on disable, and returns
  the clamped topology before the MADT census.  Final build `03a65c594987`
  produced image `0859c920…`; workspace `010b148fb813` passed 2,246 tests,
  matrix `98fb5105c19c` passed 20/20, and all four header-fault comparisons plus
  the normal control match.  Missing-MADT completeness, the type-2 raw mismatch,
  physical-map cases, and other SMP gates remain open; `smp` stays `recheck`.
  Evidence: `docs/evidence/smp-locking/mpc-up-fallback-20261230/`.
- Local commit `3c273ee2` preserves the pinned false state for the no-MPS/no-selected-MADT empty scan
  instead of raising `mp-absent`.  Build `fe3f9a3596b8` produced image `68a6722b…`;
  workspace `cfaf8137e66a` passed 2,246 tests, matrix `e72d17d3a77a` passed 20/20,
  and the injected 19-observation comparison plus the 17-observation valid-MADT
  control match.  Other missing-MADT/MPS combinations, full warning traces,
  physical-map cases, and the other SMP gates remain open; `smp` stays `recheck`.
  Evidence: `docs/evidence/smp-locking/no-mps-no-madt-20261230/`.
- Local commit `da7797b3` implements strict early `acpi_apic_instance`
  parsing, instance-aware lookup, and the post-scan duplicate probe.  Its
  workspace exercise passes 2,201 tests, and matrix job `92a69727d62d` passes
  20/20 DIFF-PASS on image `cd93a5b3…`; default and malformed controls match.
  The missing-selected-MADT UP/MPS fallback remains open and is not a
  full-domain pass.  Evidence:
  `docs/evidence/smp-locking/duplicate-madt-20261230/`.
- Local commit `0e9ba1d0` implements copied-blob override consumption and
  physical installation before `initmem_init`, including the equal/older
  revision bit transition.  Its revised workspace exercise passes 2,199 tests
  with zero failures or ignored cases, and fresh standard/equal-revision
  pinned differentials match the ACPI windows.  Payload build/verify passed on
  image `a107e845…`.  Matrix job `18405dbe2813` failed 18/20 on a truncated
  flag-2048 capture; two independent retries passed the affected checks.
  Fresh full matrix job `29f182ec8959` passed 20/20 DIFF-PASS on the same
  image, with the permitted `reg256` PIT retry preserved.  The pre-fix
  counterexample and remaining malformed-input, production-RCU, lifetime,
  and other SMP gates stay open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/initrd-scan-20261230/final/` and
  `matrix-consumed-retry/`.
- The bounded initramfs malformed-boundary follow-up validates all newc header
  fields, clean EOF, raw/gzip boundary diagnostics, unterminated names, and
  broken padding while retaining partial extraction state. Final image
  `2ec22ef8…` passes 20 selected raw/gzip differentials, workspace job
  `b046b2a6a528` (2,493 tests), and Q35 matrix job `8138ee8c5158` (20/20, no
  retries). Mid-body/partial-header truncation, other trailing malformed forms
  archives, other compression/decompression failures, no-init panic behavior,
  and full rootfs/general parity remain open. Evidence:
  `docs/evidence/smp-locking/initramfs-malformed-20261231/final/`.
- The trailer follow-up resumes the outer newc walk after `TRAILER!!!`, covers
  raw/gzip trailing errors, and proves concatenated-init consumption on image
  `316be2bc…`. Eight targeted differentials plus two controls match; workspace
  job `dbe6177ad153` passed 2,495 and Q35 matrix job `6882cacb36b3` passed
  20/20 with no retries. Hardlink/inode identity and nlink > 1 transitions, other malformed/truncated
  forms, decompression failures, and full rootfs/general parity remain open.
  Evidence: `docs/evidence/smp-locking/initramfs-trailing-20261231/`.
- The duplicate-name follow-up replaces same-name `nlink == 1` regular entries
  and handles non-regular removal/re-creation on image `7d9e3fb3…`. Raw and
  gzip duplicate-init probes run the second marker on both sides; workspace job
  `b0f3828b6e6d` passed 2,496 and Q35 matrix job `2ab25c135fea` passed 20/20
  with no retries. Hardlink/inode identity and `nlink > 1` transitions, other
  truncation/decompression cases, and full rootfs/general parity remain open.
  Evidence: `docs/evidence/smp-locking/initramfs-duplicate-20261231/`.
- The gzip-error follow-up preserves partial inflate output and pinned inner
  diagnostics on image `969eb871…`. The truncated stream matches full init and
  shutdown; short-header, bad-CM, and corrupt-DEFLATE diagnostics also match.
  Workspace job `15c409668482` passed 2,498 and Q35 matrix job `619c13ac267e`
  passed 20/20 with no retries. Other compression/concatenated streams, no-init
  panic behavior, hardlink identity, and full rootfs/general parity remain open.
  Evidence: `docs/evidence/smp-locking/initramfs-gzip-errors-20261231/clean/`.
- Local commit `ae0ae86b` replaces the Q35-only count/order assertion with
  live index, signature, revision, and flag validation.  Build `d906a9e7e2a6`
  produced image `12db72b5…`; workspace `06474b72b636` passed 2,248 tests and
  matrix `51b99f99fae1` passed 20/20.  The `pc` prefix matches 18 observations,
  but the later `device-probe window out of model` failure remains open;
  `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/firmware-desc-pc-20261230/`.
- Local commit `3717843f` supplies the missing namespace caller after
  the interrupt-link window.  Build `1a84465a0f02` produced image `71a20ee1…`;
  workspace `79ae230b5f38` passed 2,248 tests and matrix `be7c1a42cb9e` passed
  20/20.  Disabled CPU3 matches all 15 selected observations including the
  hot-add event; the all-enabled control matches all 14 and emits no event.
  Production outgoing-CPU RCU/uevent, full online transition, scheduler/IRQ
  interleaving, and other SMP gates remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/hotadd-scan-20261230/`.
- Local commit `a87bf5bb` models the pinned `SYSTEM_RUNNING`
  predicate and emits the offline message only after a successful real removal
  in that state.  Restored build `457fde67a030` produced image `2a554534…`;
  workspace `f77f390edc45` passed 2,248 tests and restored matrix `4de08ff55d06`
  passed 20/20.
  The running remove/reinsert differential matches masks, QMP events, and both
  messages.  Early boot-time removal admission is mismatched (the reference
  retains CPU1 while Rust removes it and panics), and the complete system-state
  enum, production outgoing-CPU RCU/uevent, and other SMP gates remain open;
  `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/offline-log-20261230/`.
- The restored type-2 probe on image `2a554534…` confirms the pinned raw
  idle-task panic before `..TIMER` versus Rust `timer-no-cfg`; the type-1
  control matches `..TIMER` and orderly shutdown.  The mismatch and complete
  C warning/register traces remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/type2-cfg-20261230/restored/`.
- Restored default MPS types 3-7 match the reference's configuration and
  `..TIMER` output and reach orderly shutdown; type 5 also matches both ELCR
  fallback messages.  The type-2 raw-NULL mismatch and ACPI enable-fail/disable
  lineage remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/type2-cfg-20261230/restored/types-3-7/`.
- Local commit `128ce13b` distinguishes an absent table from a present empty
  table and now performs the real conf1/direct type-1 path with no ECAM records.
  Build `2ef604434591` produced image `765958b3…`; workspace `b9b285d86524`
  passed 2,249 tests and Q35 matrix `084e53887b3d` passed 20/20.  The `pc`
  probe still stops at ACPI `enable-fail` instead of the reference's ACPI-disabled
  continuation, so full `pc` parity and the disable lineage remain open;
  `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/firmware-desc-pc-20261230/no-mcfg/`.
- Local commit `8795dbdf` adds the XArray-backed IDA with real per-HID
  allocation and pinned range/lifecycle regressions.  Its final workspace
  exercise passes 2,195
  tests, a 507-step pinned-C differential matches in debug and release, and
  final2 matrix job `191dc1c9eb21` passes 20/20 on image `88e80c3e…` after
  build/verify (one permitted PIT retry).  The bounded bitmap pool, serialized
  host model, per-HID object removal, and permanent production outgoing-CPU
  RCU producer remain open; `smp` stays `recheck`.  Evidence:
  `docs/evidence/smp-locking/ida-xarray-20261230/README.md`.
- Bounded CPU hot-add device-check handling now admits DSDT firmware slots,
  resolves `_MAT`/MADT identity and topology mapping failures, and matches the
  reference `_OST` source 1/status 0 plus LAPIC diagnostic without growing the
  native topology. Workspace job `846f25b9597c` passes 2,175 tests, release
  affected crates pass 265 tests, and matrix job `ad8666fbff91` passes 20/20
  on image `b57d2ab8…`. Successful hot-add registration/online transition,
  permanent live RCU production, online-capable possible-but-not-present
  topology, and the other SMP gates remain open; `smp` stays `recheck`.
  Evidence: `docs/evidence/smp-locking/hotadd-device-check-20261230/README.md`.
- Local commit `c5375c9a` adds uncompressed-initrd ACPI overrides and
  successful hot-add registration/binding. Workspace job `cb170c17381e` passes
  2,179 tests with zero failures or ignored cases; retry matrix job
  `2930454692bc` passes 20/20 DIFF-PASS after the initial truncated-capture
  failure and independent retries are preserved. The uncompressed differential
  matches override addresses, `CPU3 has been hot-added`, and `_OST` source
  1/status 0. Independent state reads show possible `0xf`, present `0x7 -> 0xf`,
  and online `0x7` unchanged; fresh reference traces do not show an automatic
  `cpu_up`. Permanent live RCU production, general AML, scheduler/IRQ
  interleaving, `maxcpus>4`, registry/descriptor lifetime, and the other SMP
  gates remain open; `smp` stays `recheck`. Evidence:
  `docs/evidence/smp-locking/hotadd-initrd-20261230/README.md`.
- The uncommitted XArray ownership candidate passes workspace job `04077ca1f047`
  (2,180 tests, zero failures or ignored cases) and final matrix job
  `ea55c420850c` (20/20 DIFF-PASS, eight complete panic-free boots) on image
  `4e0a81d6…`. Valid `-smp 3,maxcpus=4` remove/reinsert also matches the
  reference on that image. Permanent payload XArray production/migration, general
  AML, scheduler/IRQ, `maxcpus>4`, lifetime, duplicate `-acpitable`, and W+X
  remain open; `smp` stays `recheck`. Evidence:
  `docs/evidence/smp-locking/hotadd-rcu-20261230/README.md`.
- The W+X production candidate enables conditional EFER.NXE on BSP/AP entry
  paths and NX on uncovered huge PMDs. Workspace job `8d9952b0bd39` passes 2,181
  tests with zero failures or ignored cases; final matrix job `dbf0a7aaea47`
  passes 20/20 DIFF-PASS with eight complete panic-free boots and zero W+X pages
  on image `0b92ee2f…`. Final remove/reinsert also matches the reference. The
  uncompressed layout retains its pre-existing `f15 tables rsdp-bootparam`
  sentinel; permanent payload XArray production and the other SMP gates remain
  open. Evidence: `docs/evidence/initmem/wx-nx-20261230/README.md`.
- Post-eject `_STA` now distinguishes ACPICA short-buffer integer repair from
  package/oversized-buffer externalization overflow, and package results no
  longer expose a dropped interpreter-slot index. The staged candidate passes
  2,173 workspace tests, 203 release `acpi-parse` tests, SLUB debug and release
  (395 each), and 40 tooling tests. Payload build/verify, normal QMP removal,
  and final matrix job `389b717ee37a` pass 20/20. The empty package produces
  the pinned `0xb` warning in both implementations. Evidence:
  `docs/evidence/smp-locking/hotplug-sta-opaque-pkg-20261230/`. Insertion
  re-add aborts in QEMU while a fresh-slot add passes; Rust SMP=3 disabled
  topology, live RCU callback production/migration, general AML forms, and real
  scheduler/IRQ interleaving remain open; `smp` stays `recheck`.
- Interrupted offline recovery now resumes callback migration at state 84 and
  the online-count update at state 42 after an injected unwind, while lower
  inconsistent states remain fail-loud. The focused target passes ten tests;
  the workspace exercise passes 2,157 tests, SLUB debug/release pass 395 each,
  and 40 tooling tests pass. Payload build/verify passed and recovery QEMU
  matrix job `b845845d90c0` passed 20/20 after a full-log audit. Evidence:
  `docs/evidence/smp-locking/rcu-offline-recovery-20261230/`. A live payload
  offline caller and the other hotplug/dependent gates remain open.
- Partial idle-dead entry validation now rejects an inconsistent state before
  any mask or callback mutation when the owner has not recorded the required
  report, migration, or count update. The focused target passes eight tests,
  the fresh workspace exercise passes 2,155 tests, and SLUB debug/release pass
  393 each. Payload build/verify passed. Matrix job `d3e235c96beb` passed 20/20
  but is stale after a comment-only Rust correction. The corrected workspace
  exercise passes 2,155 tests and final payload build/verify passed. Final QEMU
  matrix job `a7d1d4f73907` passed 20/20 after a full-log audit. Evidence:
  `docs/evidence/smp-locking/rcu-offline-partial-state-20261230/`. Valid
  interrupted-transition recovery and the live payload hotplug caller remain
  open.
- The production RCU offline owner now connects the real GP/per-CPU guards and
  outgoing task to `rcutree_report_cpu_dead`, the `CPUHP_RCUTREE_PREP` count
  update, and callback migration through the real `slub_cpu_dead` callback.
  The pre-fix integration leaves `n_online_cpus=2`; the ordering/retry repair
  also covers the pinned idle-dead boundary, same-owner recovery, and both
  duplicate RCU callback directions. The fresh staged workspace exercise passes
  2,154 tests and SLUB debug/release pass 392 each. Payload build/verify passed;
  matrix job `36f951af263e` was rejected for a truncated `reg-4096` capture,
  and fresh matrix job `39ef61810f54` passed 20/20 after a full-log audit.
  Evidence:
  `docs/evidence/smp-locking/rcu-offline-ordering-20261230/` and
  `docs/evidence/smp-locking/rcu-offline-owner-20261230/`. A live payload
  offline entry point and the other hotplug/dependent gates remain open.
- CPUHP transition entry points now release `transition_active` through an
  RAII guard on callback unwinding. The pre-fix offline/up retries fail with
  `CpuhpTransitionActive`; the repaired staged workspace passes 2,147 tests
  and SLUB debug/release pass 385 each. Payload build/verify and QEMU pass
  20/20 with first-attempt boots. Evidence:
  `docs/evidence/smp-locking/cpuhp-unwind-20261230/`. Live RCU offline owner,
  reader lifetime, scheduler/IRQ interleaving, and hotplug gates remain open.
- Deferred queue completion now requires a claimed object or sheaf entry;
  premature completion is fail-loud and failed handoffs retain retry ownership.
  The pre-fix regressions fail 0/2; the repaired staged workspace passes 2,145
  tests and SLUB debug/release pass 383 each. Payload build/verify and QEMU
  pass 20/20 with first-attempt boots. Evidence:
  `docs/evidence/smp-locking/defer-ownership-20261230/`. The `irq`, `flush`,
  and live SMP gates remain open.
- The 2026-12-30 scoped CPU restoration repair adds an RAII guard for
  `SlubState::with_cpu` callback unwinding. The isolated pre-fix probe observes
  `current_cpu=1` and exits 101; the repaired probe observes `current_cpu=0`
  and exits 0. The staged workspace gate passes 2,143 tests; payload build/verify
  and QEMU pass 20/20 with one documented PIT retry. Evidence:
  `docs/evidence/smp-locking/cpu-migration-unwind-20261230/`. This covers only
  callback unwinding; live SMP scheduling, IRQ interleaving, lock ordering,
  migration/hotplug and the other dependent gates remain open. The compressed
  W+X parity repair is recorded in `docs/evidence/initmem/wx-nx-20261230/`; the
  uncompressed-layout sentinel remains open.
- SLUB RCU callback ownership is per possible CPU, the SLUB barrier dispatches
  every possible CPU, and inline plus linked offline migration preserve
  done/pending order; see `docs/design/offline-inline-migration.md`,
  `docs/design/offline-linked-migration.md`, and the corresponding evidence
  directories. The kernel `rcu_barrier_entrain` helper/state and serialized
  offline/barrier model are implemented and Miri-tested, but live offline
  transition and hotplug integration remain open. Earlier payload build/verify
  and QEMU pass 20/20 for the two queue units
  (four metadata conditions skipped; inline migration used one bounded
  `flag2048` PIT retry); see `docs/evidence/smp-locking/qemu-percpu-rcu-queue-20261229/`
  and `docs/evidence/smp-locking/qemu-offline-inline-migration-20261229/`.
- Online RCU GP snapshots are implemented in `rust/kernel/rcu/src/gp.rs` and
  regressed in `rust/kernel/rcu/tests/boot_concurrency.rs`; see
  `docs/design/cpuhp-boot-state.md` and
  `docs/evidence/smp-locking/rcu-online-snapshots-20261229/`. This verifies the
  starting/retry snapshot transition only. The serialized offline callback
  transition and blocking barrier driver are covered by the 2026-12-30 candidate;
  live hotplug remains open.
- The 2026-12-30 whole-`RcuData` candidate preserves embedded callback layouts
  with stable cell/handle access and adds serialized offline/barrier and
  descriptor-insertion rollback coverage. Official staged workspace passes 2094,
  focused Miri passes 43 plus layout 1, and combined SLUB passes 358 in both
  profiles. Evidence: `docs/evidence/smp-locking/rcu-whole-access-20261230/`.
  Live hotplug, dynamic registry storage,
  and pool release/stale-handle gates remain open.
- The 2026-12-30 registry creation rollback candidate adds transactional cleanup
  for descriptor, node/barn, per-CPU sheaf, and newest-registry-entry failures,
  with cleanup-retry and successful-retry regressions. Official staged workspace
  passes 2096; init-chain passes 18 and complete SLUB passes 360 in both profiles.
  Evidence: `docs/evidence/registry-creation-rollback-20261230/`. Dynamic registry
  storage, arbitrary destruction/ID reuse, and live
  hotplug remain open.
- The 2026-12-30 custom-freepointer creation repair matches the pinned
  `create_cache` `-EINVAL` predicates and preserves alias-before-validation
  ordering. Init-chain/create tests pass 22 + 9 in debug and release, the
  official staged workspace passes 2112, and payload verification plus the
  QEMU matrix pass 20/20. Evidence:
  `docs/evidence/freeptr-offset-20261230/README.md`. This does not close the
  `registry` row: dynamic storage, arbitrary destruction/ID reuse, pool
  release/stale handles, and live hotplug remain open.
- The 2026-12-30 invalid-flag repair returns `InvalidSlabFlags` before alias
  lookup for non-PANIC callers and preserves the `SLAB_PANIC` branch. Focused
  debug/release tests pass 23 + 9, staged workspace passes 2113, and payload
  verification plus QEMU pass 20/20. Evidence:
  `docs/evidence/invalid-cache-flags-20261230/README.md`. The registry, pool, and live-hotplug obligations remain open.
- The 2026-12-30 failed-`fput` cleanup repair makes `dentry_open` and both
  `path_openat` cleanup branches fail loud on a model invariant violation.
  A real backed-pool regression covers dentry, path-error, and O_PATH cleanup
  plus repair/retry. `fs-core` passes 192 in debug/release, staged workspace
  passes 2114, and payload verification plus QEMU pass 20/20. Evidence:
  `docs/evidence/failed-fput-cleanup-20261230/README.md`. Whole-slab release
  policy, other stale-handle consumers, dynamic registry, and live
  hotplug remain open.
- The 2026-12-30 O_PATH repair routes `do_o_path` through `vfs_open` and makes
  the O_PATH arm of `path_openat` perform the pinned lookup/open sequence with
  `FMODE_PATH | FMODE_OPENED | FMODE_NONOTIFY`. Fs-core passes 192 in
  debug/release, staged workspace passes 2114, and payload verification plus
  QEMU pass 20/20. Evidence: `docs/evidence/o-path-open-20261230/README.md`.
  Tmpfile behavior and failed-`fput` cleanup remain covered; broader pool,
  registry, and hotplug gates remain open.
- The 2026-12-30 pipe fd-allocation repair adds an owned rollback guard for
  pipe files, pseudo-dentry, inode, and reserved/installed fds. `nofile=0/1`
  regressions verify complete cleanup and retry; fs-core passes 193 in
  debug/release, staged workspace passes 2115, and payload verification plus
  QEMU pass 20/20. Evidence: `docs/evidence/pipe-fd-rollback-20261230/README.md`.
  Other creation paths, pool release/stale handles, dynamic registry, and live hotplug remain open.
- The 2026-12-30 timerfd creation repair reserves the fd before anonymous
  inode/dentry/file allocation and unwinds the context, file, pseudo-dentry,
  inode, and reserved/installed fd in pinned order on failure. Fd, inode,
  dentry, and file exhaustion plus retry pass 6/6 in debug/release; fs-core
  passes 197 in both profiles, staged workspace passes 2119, and payload
  verification plus the corrected QEMU matrix pass 20/20. Evidence:
  `docs/evidence/timerfd-fd-rollback-20261230/README.md`. Singleton anonymous-
  inode/private-data representation, payload integration, pool release/stale
  handles, dynamic registry, and live hotplug remain open.
- The 2026-12-30 fresh-slab partial-list repair validates lock ownership and
  boundaries before object, `inuse`, and freelist effects in
  `alloc_from_new_slab`. Lock-contention and poisoned-boundary regressions pass,
  full SLUB passes 379 in debug/release, staged workspace passes 2121, and
  payload verification and the corrected QEMU matrix pass 20/20; job
  `f542e6557784` was ACKed after evidence preservation. Evidence:
  `docs/evidence/slab-partial-preflight-20261230/README.md`.
  Whole-slab release/stale handles, later buddy recovery, dynamic registry, and live hotplug remain open.
- The 2026-12-30 eventfd creation repair reserves the fd before anonymous
  inode/dentry/file allocation, assigns the IDA identity after file preparation,
  and unwinds the context, file, pseudo-dentry, inode, and reserved/installed fd
  in pinned order on failure. Fd, inode, dentry, and file exhaustion plus retry
  pass 6/6 in debug/release; fs-core passes 201 in both profiles, staged
  workspace passes 2125, and payload verification and the corrected QEMU matrix
  pass 20/20; job `d2c40015fdd6` was ACKed after evidence preservation. Evidence:
  `docs/evidence/eventfd-fd-rollback-20261230/README.md`. Singleton anonymous-
  inode and IDA lifecycle semantics, payload integration, pool release/stale
  handles, dynamic registry, and live hotplug remain open.
- The 2026-12-30 signalfd creation repair reserves the fd before anonymous
  inode/dentry/file allocation and unwinds the context, file, pseudo-dentry,
  inode, and reserved/installed fd in pinned order on failure. Fd, inode,
  dentry, and file exhaustion plus retry pass 6/6 in debug/release; fs-core
  passes 205 in both profiles, staged workspace passes 2129, and payload
  verification passes. QEMU job `b36001241104` passed **20/20** with exit 0 and
  was ACKed after preserving the matrix, attempts, image metadata, and independent
  input review. Evidence: `docs/evidence/signalfd-fd-rollback-20261230/README.md`.
  Singleton anonymous-inode and signal-delivery semantics, payload integration,
  pool release/stale handles, dynamic registry, and live hotplug remain
  open.
- The 2026-12-30 inotify creation repair reserves the fd before anonymous
  inode/dentry/file allocation and unwinds the group, file, pseudo-dentry, inode,
  and reserved/installed fd in pinned order on failure. Fd, inode, dentry, and file
  exhaustion plus retry pass 7/7 in debug/release; fs-core passes 209 in both
  profiles, staged workspace passes 2133, and payload verification passes. QEMU
  job `113551bdc46e` passed **20/20** with exit 0 and was ACKed after preserving
  the matrix, attempts, image metadata, and independent input review. Evidence:
  `docs/evidence/inotify-creation-rollback-20261230/README.md`. Singleton
  anonymous-inode and group lifetime semantics, the fixed 16-group registry,
  payload integration, pool release/stale handles, dynamic registry,
  and live hotplug remain open.
- The 2026-12-30 memfd creation repair reserves the fd before shmem file/inode/
  dentry allocation and unwinds the entry, file, pseudo-dentry, inode, and
  reserved/installed fd in pinned order on failure. A full 64-entry `MemfdTable`
  returns `-ENOMEM` rather than publishing without private state. Fd, inode,
  dentry, file, and full-registry exhaustion plus retry pass 7/7 in debug/release;
  fs-core passes 214 in both profiles, staged workspace passes 2138, and payload
  verification passes. Original QEMU job `5e27cb4a577e` was interrupted after a
  shared-image overwrite and was ACKed only as a failed harness run. Fresh recovery
  job `c0f101d61aaa` passed **20/20** with exit 0 and was ACKed after preserving the
  recovered matrix, attempts, image metadata, and independent input review. Evidence:
  `docs/evidence/memfd-creation-rollback-20261230/README.md`. Shmem/hugetlb
  representation, fixed 64-entry registry, seal/release lifetime, payload
  integration, pool release/stale handles, dynamic registry, and live
  hotplug remain open.
- The 2026-12-30 pipe error-precedence repair propagates `d_alloc_pseudo` errors
  while preserving the pinned inode `-ENFILE` special case. Dentry and second-file
  exhaustion plus retry and the inode control pass 6/6 in debug/release; fs-core
  passes 217 in both profiles, staged workspace passes 2141, and payload
  verification passes. QEMU job `43701bbc972f` passed **20/20** with exit 0 and
  was ACKed after preserving the matrix, attempts, image metadata, and independent
  input review using the distinct preserved image path. Evidence:
  `docs/evidence/pipe-error-precedence-20261230/README.md`. Notification-pipe watch
  queues, shared pipe inode lifetime, payload integration, pool release/stale
  handles, dynamic registry, and live hotplug remain open.
- Offline GP boot snapshots are initialized in the same RCU path and checked
  to remain unchanged during starting; see
  `docs/evidence/smp-locking/rcu-offline-boot-snapshots-20261229/`. Dead
  snapshot capture and the production offline transition remain open; linked
  queue migration and the barrier helper/state are separate implemented units.
  Payload build/verify and the pinned QEMU matrix pass 20/20 (four metadata
  conditions skipped); see `docs/evidence/smp-locking/qemu-rcu-boot-snapshots-20261229/`.
- The bounded epoll creation rollback in `docs/design/epoll-creation-rollback.md`
  verifies fd/inode/dentry/file exhaustion and retry through `do_epoll_create`.
  It does not close `files`: singleton anonymous-inode/private-data representation,
  `next_ino`, payload integration, and the existing pool/grace/stale-handle gates
  remain open. Evidence is in `docs/evidence/epoll-creation-rollback-20261229/`.
- The 2026-12-28 detached-slab RCU overflow correction is recorded in
  [the focused evidence](../evidence/smp-locking/rcu-slab-overflow-20261228/README.md);
  it does not close `smp`, `discard`, or `reclaim`, and sheaf/deferred
  queue bounds remain separate recheck items.
- The post-`dec_slabs` continuation preflight and its two caller regressions are
  recorded in
  [the focused evidence](../evidence/smp-locking/rcu-slab-overflow-20261228/post-dec-deferred-preflight-20261228/summary.txt).
  They do not close `smp`, `discard`, or `reclaim`; later buddy/PCS failures,
  public bulk remainder recovery, and live concurrency remain open.
- The combined barn and immediate-free zone-preflight corrections are recorded in
  [combined evidence](../evidence/smp-locking/rcu-slab-overflow-20261228/combined-preflight-20261228/summary.txt).
  They cover invalid barn objects and charged lookups plus the zone-initialized
  last-free and shrink cases; they do not close `smp`, `discard`, `reclaim`, or
  the remaining buddy, public-bulk, payload, and live-concurrency gates.
- The zone/order preflight and deferred enqueue/shrink corrections are recorded in
  [order-preflight evidence](../evidence/smp-locking/rcu-slab-overflow-20261228/order-preflight-20261228/README.md).
  Native debug/release and the debug workspace passed for the combined candidate;
  alignment/range and PCP capacity have live native/debug-workspace evidence.
  RCU continuation promotion recovery has live native/debug-workspace evidence;
  other deferred RCU failure legs, public-bulk recovery, and live concurrency
  remain open.
- Bulk allocation now frees its fast-path prefix when the slow path returns
  `Err`; the focused regression verifies ownership, repair, and retry. This is
  separate from the unresolved public-free remainder and count-aware slow-refill
  error cases, and does not close live concurrency. Workspace job `ddb87e8d084a`
  passed 1,932 tests with matching staged identity.
- Refill-only freelist preflight rejects malformed chains before collection or
  detach without changing direct partial-collection callers. Native suites pass
  321 tests/profile; workspace job `75a7c5c0554a` passed 1,933 tests with matching
  staged identity. Other post-output recovery and live concurrency remain open.
- Public bulk entry validates all existing slab-owned RCU continuations before
  the first group. The invalid-chain regression preserves `p`, slab counters,
  slab count, and pending RCU work; native suites pass 322 tests/profile. Workspace
  job `212d3a49f41e` passed 1,934 tests with matching staged identity. Internal
  bulk and remainder-aware flush entries use the same guard; native suites pass
  322 tests/profile. Workspace job `b8ff48943a7e` passed 1,934 tests with matching
  staged identity. `free_to_pcs_bulk` also checks complete per-slab input counts
  before partitioning; its underflow regression preserves the earlier batch and
  native suites pass 323 tests/profile. Later post-builder errors and objects
  already transferred before other fallback failures remain open. Workspace job
  `0dd2f4c3d667` passed 1,935 tests with matching staged identity. The non-sheaf
  public loop applies the same count guard; its earlier-group regression passes
  and native suites pass 324 tests/profile. Later post-builder errors and objects
  already transferred before other fallback failures remain open. Workspace job
  `feadaf23db6a` passed 1,936 tests with matching staged identity.
- [Allocation and consumers](foundations.md), [locking](slub-locking-audit.md)
  and [shrink evidence](../evidence/cache-shrink/README.md). For the
  `reclaim` / `discard` cycle, sheaf callbacks can bulk-free objects,
  triggering another deferred slab release. Verify both directions.
- Bounded x86-64 syscall register ABI follow-up on image `0f4314a6…`:
  `syscall_entry` restores `rdi`, `rsi`, `rdx`, and `r10` while retaining the
  dispatcher result. The same-input valid-write and pointer-control
  differentials pass; workspace job `4033634e50fa` passed 2,560 tests and Q35
  matrix job `9936947cdf74` passed 20/20 with no retries. `dispatch` remains
  `recheck` for full syscall, devtmpfs, process-address-space, and SMP gates;
  complete initial-stack auxv/stack randomization also remains open. Evidence:
  `docs/evidence/smp-locking/syscall-register-abi-20261231/`.
- Bounded initial exec-stack auxv follow-up on image `74b6910a…`: the metadata
  builder copies filename/envp/argv before `arch_align_stack`, then platform and
  optional random strings, and emits 19 producer-backed entries. The filtered
  `norandmaps` differential matches scalar values, filename/platform strings,
  pointer order, and alignment. Workspace job `f5e641d26d75` passed 2,564 tests;
  Q35 matrix job `caec05b5b958` passed 20/20 with `flag2048` on attempt 3 after
  two PIT retries. VDSO, secure-exec, CRNG bytes, nonzero stack randomization,
  full auxv parity,
  and the recorded SMP/RCU/IRQ gates remain open; `dispatch` and `smp` stay
  `recheck`. Evidence: `docs/evidence/smp-locking/init-stack-auxv-20261231/`.
- [Source comparison and remaining limits](../engineering/dependency-audit.md).
  [Earlier subsystem records](08-functional-obligations.md) remain in scope.
  Promote actionable dependencies as their callers are traced.
