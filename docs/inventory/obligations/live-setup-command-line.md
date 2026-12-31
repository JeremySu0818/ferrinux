# Setup command-line allocation follow-up — 2026-12-31

For the pinned `CONFIG_BOOT_CONFIG=n` and `CONFIG_CMDLINE_BOOL=n`
configuration, `setup_command_line` now allocates and zeroes saved and static
buffers through the live memblock producer, installs their pointers in C's
failure order, copies both only after both allocations succeed, and publishes
the ready state afterward. The saved buffer feeds the command-line echo; the
static buffer feeds initcall-blacklist parsing with a bounded zeropage fallback
for earlier callers.

Candidate image `c0365831…` passes workspace job `27fda5d88bdb` (2,532 tests),
build/verify job `63c4f72f22ca`, and Q35 matrix job `53d7834c3c71` (20/20, all
boots on attempt 1, no retries). The live GDB witness confirms two distinct
31-byte buffers with the expected contents and NUL terminators. The initial
NPROC probe remains DIFF-FAIL: reference `7881` versus Rust `8029`; the snapshot
estimate is `0x7d778`, while the resulting limit is unchanged by the integer
formula.

First- and second-allocation failure witnesses now confirm the publication
ordering on both implementations; see `docs/evidence/smp-locking/cmdline-alloc-failure-20261231/`.
They are intentional-kill state witnesses, not serial-log differentials. Other
direct zeropage consumers, exact NPROC/reservation geometry, other early
producers, VT8237 RESUME_EARLY, and general VFS/SMP gates remain open.

Evidence: [command-line milestone](../../evidence/smp-locking/cmdline-alloc-20261231/README.md).
