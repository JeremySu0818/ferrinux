# Netlink `SO_LINGER` option — 2026-12-31

Status: bounded 8-byte `SO_LINGER` set/get support is implemented and verified. The
active `smp` obligation remains `recheck`; other socket options, sysfs, CRNG,
listener RCU, and other SMP gates remain open.

## Counterexample and owner

Pinned `sk_setsockopt` imports the first integer before rejecting a short
linger record, then imports the complete two-word `struct linger`. Enabling
stores a flag and converts `l_linger` to an unsigned jiffy timeout with
`MAX_SCHEDULE_TIMEOUT` clamping; disabling changes only the flag.
`sk_getsockopt` returns the eight-byte record and copies only the requested
prefix. The previous Rust handler returned `ENOPROTOOPT` for this option.
`UserNetlinkSocket` now owns the flag and jiffy timeout, while the byte-oriented
option result lets the syscall adapter preserve existing integer-option and
`SO_ERROR` copy behavior.

The probe checks initial state, enable/disable history, negative timeout
conversion, long input records, short and bad-pointer set errors, partial and
long gets, and bad-pointer get errors. It retains the reuse, identity, OOB,
large-datagram, and `SO_ERROR` controls. Reference and pre-change logs are in
`before/`; `before/comparison.txt` records the expected pre-change mismatch.

## Verification state

- The pre-change image `e9a1bcbfbe253c6f75ab2893329bb6a27be1d64df0e60a19a96749801f21d1ee`
  and its raw probe logs are preserved in `before/`.
- Focused net-core tests pass **42/42** and kernel-syscall tests pass **7/7** in
  both debug and release. Touched-crate rustfmt and Clippy checks pass; payload
  diagnostics remain at the existing baseline.
- Build job `4d3f2f6b985c` exited 0 and produced image `8d2d772f…`; `verify.log.gz`
  records successful `xtask verify`. The complete normalized differential is
  **DIFF-PASS** (3,384 bytes per side), including all linger and prior controls.
- The pre-change Rust transcript intentionally differed because linger was
  unsupported; `before/comparison.txt` preserves that counterexample.
- Workspace job `31d2e6876cd6` passed **2,365 tests** across 392 result groups
  with zero failures or ignored cases and `Exit 0`; its header matches the four
  changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt` preserve
  the result. Matrix job `742887b264d2` passed **20/20 DIFF-PASS** with one
  attempt per boot on image `8d2d772f…`; all eight raw boot logs reached
  completion without a model panic.

## Reproduction

```sh
python3 docs/evidence/smp-locking/netlink-linger-20261231/compare_linger.py \
  docs/evidence/smp-locking/netlink-linger-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-linger-20261231/rust-after.log.gz
```
