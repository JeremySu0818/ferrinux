# Unknown-option overflow termination — 2026-12-31

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.
Final candidate image: `51974e372111dbb855b20e80d345bcbc625d055f0e85b3f4704a52f59ffd46f7`.

## Implementation boundary

The change adds length-gated FADT RESET_REG GAS/value metadata and uses the
indexed installed FADT (`F15_GLOBALS.fadt_index`) for the deferred overflow
panic path. `panic=` now has a real signed timeout producer, including the
pinned malformed-value diagnostic and preservation of the last successful
value. Nonzero timeout enters a real emergency-restart sequence; zero retains
the panic loop and end-of-panic line. The normal `ISA_DEBUG_EXIT` orderly
shutdown remains a separate path.

The first reset attempt uses the FADT System-IO register with ACPICA's 8-bit
write semantics. The default x86 sequence then performs real keyboard-controller
fallback attempts. System-memory/PCI reset-register producers, EFI/BIOS restart,
`reboot=` mode selection, and the reference panic backtrace are not fabricated;
they remain open gates. This is a bounded termination result, not completion of
the full rewrite.

## Counterexample and internal witness

The old candidate printed the correct overflow message and then reached
`halt_forever`, producing runner `3`/QEMU timeout `124`; the reference reached
`native_machine_emergency_restart` → `acpi_reboot` and produced runner `4`/QEMU
exit `0`. A hard-coded reset port/value, an unconditional restart, first-FACP
selection, and debug-exit substitution are distinct wrong implementations.

`live-fadt/` records the stronger control: patching only test VM reset metadata
to `0x501`/`0x31` makes both implementations exit QEMU `99`, proving that the
candidate consumes live FADT data rather than the observed `0xcf9`/`0x0f`
constants. `diagnostics/table-topology/` retains the earlier failed attempt in
which QEMU appended a duplicate FADT and the candidate correctly stopped at its
existing topology gate.

## Build and verification

- Final build job `795c23d2d3b9` passed; `build-record.json`, raw build log, and
  `verify.log` are preserved. The image round-trip and ABI checks pass.
- Final formatted workspace job `f145ebf399d7` passed **2,565 tests**, zero
  failed and zero ignored across 415 result groups. `workspace-final2.log.gz`
  embeds the matching HEAD, reference pin, and staged Rust snapshot.
- Debug and release focused tests pass: 18 `acpi-parse` parse tests and 11 init
  unknown-option tests in each profile. The complete affected release crates
  also pass 249 tests with zero failed and zero ignored. Crate Clippy checks
  pass; payload target Clippy has the same 46-warning baseline as `HEAD` with
  no new or removed diagnostics. `probes/image-identity.txt` records that all
  ten candidate log metadata files name the final image hash.
- Ten paired probes in `probes/` pass the stated message/termination comparison:
  normal controls, argv/env/after-dashes overflow, zero/positive/malformed
  `panic=` cases. These are targeted comparisons, not full-boot or full panic
  output parity; raw streams are retained.
- The live-FADT GDB control in `live-fadt/` passes on the same image.

## Q35 matrix

Matrix job `25fc49748491` passed **20/20 DIFF-PASS** on the immutable final
image. All 20 comparisons have zero hard-check failures; all eight final logs
reach orderly init completion with QEMU `99` and no model sentinel. `reg4096`
required three attempts: attempts 1 and 2 hit the documented PIT-failure
sentinel, and attempt 3 reached the model. All other boots succeeded on attempt
1. Raw comparisons, attempts, metadata, and the strict inspection report are
preserved under `matrix/`.

The deferred indexed-second-FADT control also passed after the matrix: the
candidate selected appended descriptor index `7` and exited QEMU `99` through
its patched reset register. See `live-fadt/indexed-control/`; the initial
harness-address failure is retained separately under `diagnostics/`.

## Open gates

Full panic stack-dump/backtrace parity, System-memory and PCI reset-register
writes, EFI/BIOS restart, `reboot=` mode handling, other malformed setup
handlers, quiet/loglevel behavior, complete auxv/VDSO/secure-exec/CRNG/stack
randomization, NPROC reservation geometry, and the recorded VFS/PM/registry/
krealloc/RCU/IRQ/online/SMP gates remain open. No original gate is closed by
this bounded evidence.
