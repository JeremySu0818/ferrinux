# Opaque package results and SMP blockers

This follow-up changes `OutVal::Pkg` from an index into the interpreter's
dropped `PackageStore` to an opaque unit variant.  Empty and nonempty package
regressions verify that no slot index escapes, while the post-eject `_STA`
path retains the pinned `AE_BUFFER_OVERFLOW` (`0xb`) result.

## Verified candidate

- Staged workspace: **2,173 passed**, 0 failed, 0 ignored (`RUN.log.gz`).
- Release `acpi-parse`: **203 passed**, 0 failed, 0 ignored
  (`acpi-parse-release.log.gz`).
- SLUB debug and release: **395 passed each**, 0 failed, 0 ignored
  (`slub-debug-release.log.gz`).
- Repository tooling: **40 tests passed** (`tooling.log.gz`).
- `acpi-parse` and `pnp` clippy passed; target `kernel-x86-64` clippy completed
  with the existing payload warnings (`clippy.log.gz`).
- Payload `payload-hotplug-sta-opaque-pkg-20261230` builds and verifies.  Image
  SHA256 is
  `7d454300c8ba6b5d027e5ba416b622de0b0532a377cefed88667b2fedd87a3b5`
  (`payload-build-record.json`, `payload-verify.log.gz`).
- The empty-package live probe still logs `Status check after eject failed
  (0xb)` and final `_OST` status 0.  Normal QMP removal produces `_OST` 132
  then 0 and leaves online mask `0xd` (`probe-artifacts.tar.gz`).
- Final matrix job `389b717ee37a` exited 0 with **20/20** comparisons.  All
  eight boots reached the init completion marker on attempt 1 and all metadata
  records name the same image hash (`matrix-logs.tar.gz`,
  `payload-matrix-job.json`).

## Blockers kept open

`blocker-probes.tar.gz` preserves the insertion and RCU experiments:

- Removing and re-adding CPU 1 or CPU 2 aborts QEMU at `device_add` (rc=-6),
  including when the original ID is reused.  A fresh slot with
  `SMP=4,maxcpus=5` and `CORE_ID=4` succeeds in the reference VM.  Reference
  `SMP=3,maxcpus=4` plus fresh `CORE_ID=3` also succeeds, but the Rust payload
  refuses that boot with `f15b lapic-disabled out of model 0x3`; possible but
  disabled topology and hot-add notification handling remain unimplemented.
- A breakpoint on the payload's real `rcu_barrier_callback` is not reached
  during normal removal.  The offline owner has no barrier-drive call, and
  SLUB's `RcuQueue` is separate from the GP callback bank.  Live callback
  migration therefore needs a real producer integration, not a synthetic
  callback or an inference from empty post-transition lists.
- The matrix's W+X `FAILED` verdict is the previously documented QEMU NX-on-
  4-KiB-leaf RSVD limitation, not a safe parity fix to force in this unit.

General AML forms, live RCU production/migration, insertion/online transitions,
real scheduler/IRQ interleaving, `maxcpus>4`, and W+X parity remain open.  The
`smp` obligation remains `recheck`; this is not full rewrite acceptance.
