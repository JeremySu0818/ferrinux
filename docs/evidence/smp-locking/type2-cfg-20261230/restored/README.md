# Restored-image MPS default probes — 2026-12-30

Status: the known type-2 mismatch is confirmed on the restored image; it remains
open.  The type-1 neighboring control passes.  No type-2 parity or fallback
completion is claimed, and `smp` remains active/`recheck`.

The probes use `scripts/mpc_default_reference.py`,
`scripts/mpc_default_rust.py`, and `scripts/mpc_default_inject.py` with
`MPC_DEFAULT_FEATURE=1` or `2`.  Each pauses QEMU, verifies and modifies the live
MPF checksum, continues, and records `probe.json`, `injection.json`, serial output,
and QEMU stderr.  The reference driver tolerates the monitor closing after the
pinned type-2 panic; the successful reference receipt is in `type2/reference/`.

- `type1/`: both kernels print the same `..TIMER` vector and reach orderly
  shutdown with `qemu_exit=99`, `completion_seen=true`, and `panic_seen=false`.
- `type2/`: the reference reaches its raw idle-task panic before `..TIMER`;
  Rust reaches the explicit `timer-no-cfg` model failure at the same boundary.
  Both have `panic_seen=true` and `completion_seen=false`.

`compare.txt` records the exact observations and image/ELF hashes.  The restored
Q35 matrix `4de08ff55d06` passed 20/20 on image `2a554534…`, but that ordinary
matrix does not exercise the type-2 injection and does not close this mismatch.
The pinned raw NULL dereference, complete C warning stacks/register dumps, and
other MPS/MPC and SMP gates remain open.  No synthetic crash, register dump,
RCU completion, or topology state is introduced.

## Additional default types

Types 3, 4, 5, 6, and 7 were also probed on the same restored image.  Both
kernels print the expected configuration and `..TIMER` vector and reach orderly
shutdown with no panic; type 5 also matches both ELCR fallback messages.  See
`types-3-7/compare.txt` and the raw `types-3-7/typeN/` receipts.  These controls
do not close the type-2 or ACPI enable-fail mismatches.
