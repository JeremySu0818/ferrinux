# Post-eject `_STA` return-object differential

The staged candidate is based on Linux pin
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` and HEAD
`fbb255bfbd8b851e2907e88ab05962400361d86a`.  It is not a claim that the
full Ferrinux rewrite is complete.

## Confirmed behavior

The pinned path is `acpi_scan_hot_remove` -> `acpi_evaluate_integer` ->
ACPICA predefined-`_STA` repair and external-object copying.  The external
buffer is a 24-byte `union acpi_object` on the pinned x86-64 ABI.

The modified `C001._STA` fixtures and raw reference/Rust runs establish:

- **Empty package:** the reference logs
  `Status check after eject failed (0xb)` (`AE_BUFFER_OVERFLOW`), followed by
  final `_OST` status 0.  The live Rust payload logs the same `0xb` and also
  exits QEMU normally.  ACPICA's package size walk needs more than the fixed
  external object buffer; the predefined-repair failure is not propagated as
  the final status.
- **Empty buffer:** ACPICA repairs it to integer 0.  Both implementations
  complete without a status-check warning.
- **One-byte buffer `{0x17}`:** ACPICA repairs it to integer `0x17`; both
  implementations log `Eject incomplete - status 0x17` and final `_OST`
  status 0.
- **Oversized buffers:** the same external-size rule maps them to `0xb`, not
  `AE_BAD_DATA` (`0x1004`); this leg is source-derived and host-regressed, not
  a separate live VM probe.  Malformed buffer declarations remain distinct
  `AmlBadBufferSize` errors and retain the existing `0x3003` mapping.

Thus the earlier hypothesis that every non-integer `_STA` result should be
`0x1004` is not correct for the pinned supported cases.  The implementation
adds a distinct return-overflow error and explicit package output rather than
collapsing those cases into `AmlOperandType`.

## Verification

- Staged workspace gate: **2,173 passed**, 0 failed, 0 ignored
  (`RUN-final.log.gz`).
- Release `acpi-parse`: **203 passed**, 0 failed, 0 ignored
  (`acpi-parse-release.log.gz`).
- SLUB debug and release: **395 passed each**, 0 failed, 0 ignored
  (`slub-debug-release.log.gz`).
- Repository tooling: **40 tests passed** (`tooling.log.gz`).
- `acpi-parse` and `pnp` clippy passed; target `kernel-x86-64` clippy completed
  with the pre-existing payload warnings (`clippy.log.gz`).
- Payload `payload-hotplug-sta-package-final-20261230` builds and verifies.
  Image SHA256 is
  `c448f5db60dfa0a49f62a438e866c0ab6c409c4d7c01ced88863e09061d191df`
  (`payload-build-record-final.json`, `payload-verify-final.log.gz`).
- Normal disposable QMP removal produces `_OST` 132 then 0, removes CPU 1,
  and leaves online mask `0xd` (`probe-artifacts.tar.gz`).
- Final QEMU matrix job `e9642adf15a2` exited 0 with **20/20** comparisons;
  all eight boots reached the init completion marker and all metadata records
  name image `c448f5db…`.  `reg256` used the documented bounded PIT retry and
  passed on attempt 2; every other configuration passed on attempt 1.  Raw
  archive and receipt are `matrix-logs.tar.gz` and `payload-matrix-job.json`.
- An earlier launch, job `e85a7094c329`, used a misspelled QEMU path and
  failed before booting (0/20 missing-log results).  It is retained as an
  invalid attempt in `matrix-failed-typo.log` and
  `matrix-failed-typo-job.json`, not counted as a candidate result.

## Reproduction inputs

`probe-artifacts.tar.gz` contains the modified AML fixtures, probe scripts,
and raw reference/Rust logs, including the failed exploratory attempts.  The
main fixtures are `dsdt-sta-package.aml`, `dsdt-sta-buffer-valid.aml`, and
`dsdt-sta-buffer-one-valid.aml`.  The reference probe can be selected with
`ACPI_TABLE` and `SERIAL`; the Rust probe uses the same `ACPI_TABLE` variable.

## Remaining gaps

Full general AML execution (including unsupported string/object forms),
live RCU callback migration observation, insertion/online transitions, real
scheduler/IRQ interleaving, the IOAPIC misroute statistic, `maxcpus>4`, and
W+X parity remain open.  The `smp` obligation therefore remains `recheck`.
