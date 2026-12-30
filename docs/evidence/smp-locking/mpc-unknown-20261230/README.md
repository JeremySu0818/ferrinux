# Late MPC unknown-entry dump — 2026-12-30

Status: the unknown-entry dump path is implemented and differentially verified;
`smp` remains active/`recheck`. Default/malformed MPC handling, full warning
stack/register dumps, hot-add/RCU/uevent, MSI/proc verification, and other SMP
gates remain open.

## Verified differential

The probe installs a reset-paused hardware breakpoint, enters QEMU physical
memory mode, changes the final MPC entry at offset 200 from type 4 to `0xff`,
recomputes the 208-byte table checksum, and verifies the complete table before
continuing. The pinned reference job `3a91454209ce` and Rust job `6fe544155d76`
both used `-smp 4` with `nokaslr` and reached QEMU exit 99 and orderly shutdown.

- Reference kernel: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.
- Rust image: `f64f3108bffc93d0beb58661587a24f07142895627ac3ca7646e58a2a29145ea`.
- Initrd: `be068436283749f6b45b0df6e9d327ff8ef7df934447a14e7501564471d3cc1c`.
- Both table images are byte-identical; modified checksum is `0xc2`.
- `dump-compare-smp4.txt` records `DUMP_SEQUENCE_MATCH True` for all 13 rows.
- `dump-full-compare-smp4.txt` additionally matches the topology cluster and
  shutdown marker: one logical package and four present CPUs.

The reference and Rust logs contain the error, `type ff`, and 13 full-table rows
with the `(____ptrval____)` prefix. The Rust log has no model panic.
`valid-reference-smp4/` and `after-rust-smp4/` preserve the raw logs, injection
results, table images, and corrected probe metadata. The original generated
metadata with its stale hardcoded `smp` field is retained as
`probe-original.json`; the corrected field is `smp: 4`.

## Mid-table unknown entry

A second probe changes entry index 4 at offset 88 from type 3 to `0xff`, leaving
later entries in the table.  Both kernels emit the same 13 dump rows and 14
selected observations, including the no-explicit-IRQ fallback, four-CPU topology,
and orderly shutdown.  Raw logs, identical table images, injection receipts, and
comparisons are in `middle-entry/`; see `middle-entry/README.md`.

## Verification

- Workspace job `f24adde8b1b9`: **2,236 passed**, zero failed, zero ignored;
  the new `hexdump` target ran both regressions. Raw log and exact staged input
  IDs are in `workspace.log.gz` and `workspace-job.log`.
- Payload build record `build-record.json` and image identity `image.sha256`
  are preserved. `verify.log` records a successful `xtask verify` on the final
  image. `clippy.log` contains only the existing payload warning set.
- Normal control job `fe8d13a0702f` reached orderly shutdown with four present
  CPUs and no model panic; see `normal-control/`.
- Full pinned-QEMU matrix job `8ae9866bc59f`: **20/20 DIFF-PASS**, all eight
  boots on attempt 1 with QEMU 11.1.4 and complete raw logs. See `matrix-final/`.

## Separate observations and rejected probes

The one-vCPU probe in `after-rust-topology-gap/` matched the dump rows but later
hit the payload's existing `f16d3-endstate` restriction because it reported four
logical packages. That separate topology-shape result is preserved, not hidden
or used to weaken the gate. The normal four-vCPU differential above is the
valid end-to-end result for this fixture family.

Earlier failed injection attempts are preserved in `rejected-*/` directories.
They include unsupported `pmemload`, loader-device non-injection, virtual GDB
address errors, monitor-stop races, software/hardware breakpoint timeouts, and
the initial reset socket-wait bug. None is used as an oracle. `valid-reference/`
and `valid-nokaslr-diagnostic/` preserve the successful transport and physical
access checks that made the reset-breakpoint method possible.

Remaining work: default MPS configuration construction, malformed MPC extent
parity, full C warning stack/register dumps, production hot-add/RCU/uevent,
full MSI/proc/sysfs verification, and the other active SMP obligations.
