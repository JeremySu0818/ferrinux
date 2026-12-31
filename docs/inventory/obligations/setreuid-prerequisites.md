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

The pinned `fork_init` (`kernel/fork.c:798-817`) computes initial `RLIMIT_NPROC`
from `memblock_estimated_nr_free_pages()` (`mm/memblock.c:1925-1963`), which
subtracts the flag-sensitive reserved-kernel total from memblock memory. The
Rust producer currently reads the buddy `nr_free_pages()` counter instead. The
memblock crate deliberately collapses reservation flags, and the payload also
records the reachable brk/page-table reservation as a no-op. The producer must
be snapshotted before `acpi_subsystem_init`, not during later SMP bring-up.
Exact producer parity therefore remains blocked on flag-aware reservation and
brk/page-table models; the bounded probe does not close it.

User-namespace creation and ID mapping, credential-slab allocation, general
LSM/audit hooks, runtime NPROC/sysctl mutation, securebits/keep-caps producers
beyond the tested helper, exec credential changes, general user-memory mappings,
and full RCU/IRQ/online/SMP parity remain open. The active dependency rows
`task`, `policy`, `dispatch`, `irq`, and `smp` remain `recheck`.
