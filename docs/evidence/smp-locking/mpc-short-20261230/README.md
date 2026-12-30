# Short declared MPC extent and no-IO-APIC timer fallback — 2026-12-30

Status: the tested 40-byte declared-extent case and its no-IO-APIC timer path
are verified.  The overall rewrite remains incomplete and `smp` stays
active/`recheck`.  This is not a malformed-MPC parity, fallback-completion, or
full-SMP-parity claim.

## Pinned reference oracle

The probe changes the declared MPC length from 208 to 40 bytes and repairs the
checksum over exactly those 40 bytes.  The pinned reference prints the fixed
MPC header fields, registers no entries from the declared entry area, emits
`BIOS bug, no explicit IRQ entries, using default mptable.`, and reaches
orderly shutdown without a `..TIMER` line.  The pre-fix Rust payload stopped at
`FERRINUX-PANIC-MODEL: f16 mpc-extent out of model 0x28`; the intermediate
mapped-parser build then reached `timer-mp-entry` because it still ran the
IO-APIC timer checks with zero registered IO-APICs.

`reference/` preserves the pinned raw log, metadata, injection, and table
images.  `before-rust/` and `after-rust-timer/` preserve the two failed Rust
attempts.  `tools/` contains the reset-paused injection and probe scripts.

## Implemented operations

The strict `MpcTable::parse` behavior remains unchanged.  `parse_mapped`
requires all 44 initialized fixed-header bytes, checksums only the declared
extent, and iterates entries only within that declared extent.  Both early and
late live MPC callers map at least the fixed header for declarations below 44
bytes and use the mapped parser; normal-length tables retain the strict parser.
The timer/vector path now follows the pinned `setup_IO_APIC` zero-IO-APIC early
return (`up_no_config || nr_ioapics == 0`) without changing the symmetric-APIC
setup or topology decisions.

## Verified unit — local commit `a058869b`

- Build job `8c8c8899cc81` exited 0 and verified image
  `12c7a6def979e778751b3153c58a62c76314e3d7fc7e46ea1c12cab555032f8e`;
  `build11/` preserves its raw log, record, and input receipt.
- Fresh workspace job `043a30a964dd` produced `workspace-final11.log.gz`, which
  passed **2,244 tests**, with zero failed and zero ignored; its header records
  the tested base, pin, and staged Rust inputs.  `workspace-final11-validation.txt`
  records the raw-log and input-identity checks.
- `after-rust-11/` records the successful short probe: QEMU exit 99,
  `completion_seen=true`, `panic_seen=false`, and no `timer-mp-entry`.
  `short-compare.txt` reports `SEQUENCE_MATCH True` for the behavior-bearing
  reference/Rust lines.
- `normal-control/` records the unmodified boot on the same image, also with
  orderly shutdown and no model panic.  `verify.log` records successful
  `xtask verify`.
- Matrix job `a74111bb86d9` passed **20/20 DIFF-PASS** on the same immutable
  image.  All eight boots reached the model on attempt 1, all completion
  markers are present, and no raw log contains a model panic.  `matrix11/`
  preserves the complete raw output and validation/receipt.
- `fmt.log` and `clippy-mpparse.log` pass.  Target kernel Clippy passes with
  the same warning multiset as the prior baseline; the host `no_std` Clippy
  attempt's unwinding-target error is preserved in `clippy-kernel-host.log`.

## Remaining gates

The default type-2 reference/Rust mismatch, other malformed MPC extents and
configurations, full warning stack/register dumps, hot-add/RCU/uevent,
MSI/proc/sysfs verification, and the other active SMP obligations remain open.
No synthetic warning stack, register dump, RCU completion, or topology state is
used to close those gates.
