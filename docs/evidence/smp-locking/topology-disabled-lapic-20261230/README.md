# Disabled-LAPIC topology repair

This directory preserves the differential evidence for the patch under review
against Ferrinux HEAD `48cac91c96778e9108c5232da81072f9cbcd6eda`.

## Valid observations

- `madt-reference.log` and `madt-rust.log` contain identical MADT bytes for
  `SMP=3,maxcpus=4`: LAPIC IDs 0, 1, and 2 are enabled and ID 3 has flags 0.
- `reference-usability-gdb.log` shows the pinned kernel calling
  `acpi_is_processor_usable` with flags 0 for ID 3 and not calling
  `topology_register_apic` for it. IDs 0–2 are registered present. The
  reference reports `Allowing 3 present CPUs plus 0 hotplug CPUs`.
- The patched Rust payload reaches `HALT-INIT`, reports the same three-CPU
  topology, brings up three CPUs, and removes CPU 1 through QMP. Its post-
  removal online mask is `0x5` (`rust-smp3.log`, `rust-smp3-serial.log`).
- The pinned reference removal produces the same remaining QMP CPU set and
  `_OST` status sequence 132 then 0 (`reference-smp3-remove.log`).
- The four-CPU control still reports four present CPUs, four task slots, and
  post-removal online mask `0xd` (`rust-smp4-control.log`).

## Build and lint

The payload build record is `payload-build-record.json`; image SHA256 is
`88085fbcb96d5b212e380c2071b2895a624900b86e6cbf25c0d20481836e1f1b`.
`cargo fmt --check -p kernel-x86-64` and the target-aware command
`RUSTFLAGS='-C panic=abort' cargo clippy --locked -p kernel-x86-64 --all-targets --target x86_64-unknown-none`
completed; the payload's existing warnings remain. Payload verification and
`check_docs.py` pass.

## Verification status

The required kernel-workspace exercise passed **2,173 tests**, 0 failed and
0 ignored (`RUN.log.gz`). Job `58da2d6197a4` independently confirmed the same
count and exit 0. The earlier root-workspace job `bda7a6c1953a` passed only 19
tooling tests and is not kernel-workspace proof. Launcher failures `68a9f500023d`
and `a1ff28067eec` executed no tests. Final matrix job `3daec03158e0` passed
**20/20** comparisons; all eight boots completed on attempt 1, all metadata
names image `88085fbc…`, and `matrix-logs.tar.gz` preserves every raw log and
comparison verdict (`payload-matrix.log.gz`, `payload-matrix-job.json`).

## Limits kept open

The online-capable/possible-but-not-present branch is unverified. Several
 disposable GDB/pmemload harness attempts failed to synchronize and are not
used as evidence. Insertion re-add, `maxcpus>4`, general AML, scheduler/IRQ
interleaving, and the pre-existing Rust W+X failure also remain open. This is
not full rewrite acceptance and `smp` remains in `recheck`.
