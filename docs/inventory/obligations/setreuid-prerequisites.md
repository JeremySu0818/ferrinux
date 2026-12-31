# `setreuid` prerequisites

Status: bounded initial-namespace `setreuid` and credential-ownership work is
implemented and partially verified on image
`13776c262ad73f7cfcaf416abe53c3db213d3b1a1941bf67124ad258964c2579`.
The Q35 matrix job `b2bfad5e50ff` passed 20/20 (one `reg2048` PIT retry; the
other seven boots were first-attempt successes). No general credential,
user-namespace, runtime-NPROC, or SMP parity is claimed.

## Implemented operations and ownership

- `Cred` remains a copied value. `Task` and `PreparedCreds` hold explicit user
  and ucount handles. Initial root objects are static for early boot; later
  registry entries use fallible dynamic storage and are removed after their
  final owner releases them.
- `prepare_creds` copies the credential and SELinux security blob, retains the
  old user/ucount owners, and supports prepare/commit/abort with rollback on
  permission, allocation, LSM, and stale-commit failures. Unpublished task slots
  return `NotCreated` instead of manufacturing credential ownership.
- `set_user` and `set_cred_ucounts` map registry allocation failure to `EAGAIN`;
  preparation failure remains `ENOMEM`. A same-ucount no-op does not require an
  NPROC producer. UID transitions update `PF_NPROC_EXCEEDED` from the destination
  counter before commit.
- Syscall 113 dispatches both UID arguments through the live credential
  producer. The initial SELinux security SID is `SECINITSID_KERNEL` (`1`), and
  commoncap UID/filesystem fixups use the current credential's securebits.

## Evidence

- Build job `434d9b79f4a7` produced image
  `13776c262ad73f7cfcaf416abe53c3db213d3b1a1941bf67124ad258964c2579`;
  `xtask verify` and the byte-exact image round-trip pass. The build record and
  raw log are in `docs/evidence/smp-locking/setreuid-final2-20261231/`.
- Workspace job `e6d6bdada950` passed **2,461 tests**, with zero failed or
  ignored cases and exit 0. The original log matches the staged Rust/tool inputs.
- Live probe job `04ec2deace72` produced a **42-line normalized DIFF-PASS**
  against the pinned reference, including permitted transitions, denied
  transitions, saved-ID behavior, and the sentinel control.
- Q35 matrix job `b2bfad5e50ff` passed **20/20**. `reg2048` attempt 1 hit the
  documented PIT flake and attempt 2 reached the model; the other seven boots
  were first-attempt successes. Raw logs and all comparisons are under
  `docs/evidence/smp-locking/setreuid-final2-20261231/matrix/`.
- Host regressions in `rust/kernel/task/tests/credential_prerequisites.rs`
  cover allocation-failure errno and atomicity, same-ucount behavior, missing
  NPROC producers, destination-counter flag updates, securebits source selection,
  and fail-closed idle task slots. Allocation failure is injected only in the
  host test allocator; it is not claimed as a live QEMU fault-injection result.
- Earlier candidates, including image `083a97fc…` and attempt-1 image
  `160e0564…`, are preserved as superseded evidence under
  `docs/evidence/smp-locking/setreuid-prereq-20261231/` and
  `docs/evidence/smp-locking/setreuid-final-20261231/`.

## Remaining boundaries

The 42-line comparison covers only the probe window from `SETREUID:start` through
`SETREUID:done`. It does not establish shutdown parity: the reference records a
general-protection fault at 1.467063 and a panic at 1.468635 after the marker,
while the Rust log ends at the marker through `isa-debug-exit`.

The final NPROC milestone on image
`c030432952178951f3050c445d14c382294ad9db6e91f2195e57026c6b089763` replaces the
buddy-counter producer with a pre-`acpi_subsystem_init` snapshot of
`memblock_estimated_nr_free_pages()`. Reservation flags are preserved through
overlap, splitting, and merging, and a dedicated `.brk` arena models DMI and
early-page-table allocation plus the used-extent `reserve_brk` transition. The
final image passes `xtask verify`, workspace job `5d90d795388a` (2,478 tests),
and Q35 matrix job `0348e1744672` (20/20, all boots on attempt 1). Evidence:
`docs/evidence/smp-locking/nproc-order-final-20261231/`.

Exact reference NPROC parity remains unresolved. The exact-image probe reports
`CUR=MAX=7881` on the pinned reference and `CUR=MAX=8030` on Rust, while `RC=0`,
`BADRC=-22`, and `NULLRC=-14` match. The mismatch is approximately 149–150
across the tested memory sizes and tracks the replacement image's different
reservation geometry. No synthetic reservation or hard-coded reference value is
used to hide it. A bounded `getrlimit` path exposes the existing task producer;
other resources remain unimplemented. A runtime mutation follow-up on image
`ef69b96b…` adds separate current/maximum fields and current-init-task
`setrlimit`/`prlimit64` support. Workspace job `68fa78cc773b` passed 2,483 tests
and final Q35 matrix job `c8f86ca41c01` passed 20/20 with no retries. Its
31-line post-initial mutation differential matches, including old-value readback,
invalid input, post-commit `EFAULT`, and unprivileged denial; the initial geometry
mismatch remains open. Evidence: `docs/evidence/smp-locking/nproc-mutation-20261231/`.
The memblock trim follow-up on image `53da317a…` ports the pinned post-ingestion
partial-page trim and incremental `total_size` behavior. Its NPROC probe still
reports reference `7881` versus Rust `8029`; the trimmed region and pre-trim
`total_size` behavior match the reference observation, but exact reservation
geometry remains unresolved. Workspace job `5c74051ec273` passed 2,532 tests,
build/verify job `ee1e78f963c6` passed, and Q35 matrix job `e63b8a7c2f2f` passed
20/20 with no retries. Evidence: `docs/evidence/smp-locking/memblock-trim-20261231/`.

The next geometry review must compare the actual reserved-region identities,
flags, and image extents at the pinned `fork_init` snapshot on both kernels.
Repair missing real reservation producers or accounting before changing the
NPROC estimate; do not synthesize a reservation or substitute a reference value.
The preserved GDB logs show 39 reference reserved regions versus 13 Rust
regions, including distinct per-CPU and metadata extents; those are producer
questions, not a license to copy the reference list. User namespaces, general
LSM/audit, other runtime NPROC/sysctl resources/PIDs,
and full SMP parity remain open.

User-namespace creation and ID mapping, credential-slab allocation, general
LSM/audit hooks, other runtime NPROC/sysctl resources/PIDs, securebits/keep-caps producers
beyond the tested helper, exec credential changes, general user-memory mappings,
and full RCU/IRQ/online/SMP parity remain open. The active dependency rows
`task`, `policy`, `dispatch`, `irq`, and `smp` remain `recheck`.
