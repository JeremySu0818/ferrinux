# Netlink `SO_RCVLOWAT` and `SO_SNDLOWAT` — 2026-12-31

Status: bounded low-water-mark option handling is implemented and verified. This does
not claim receive-queue capacity, send-queue behavior, general socket/sysfs
parity, or SMP completion. The active `smp` obligation remains `recheck`.

## Counterexample and owner

Pinned `sk_setsockopt` initializes `sk_rcvlowat` to `1`, maps a negative
`SO_RCVLOWAT` value to `INT_MAX`, and maps zero to `1`; `sk_getsockopt` returns
that state. `SO_SNDLOWAT` reads constant `1`, while its set operation reaches
the pinned `ENOPROTOOPT` default. The previous Rust handler returned
`ENOPROTOOPT` for both options.

`UserNetlinkSocket` now owns `rcvlowat`, and the shared four-byte syscall import
preserves short-length and bad-pointer ordering. The probe checks initial values,
zero/positive/negative transitions, `INT_MAX` clamping, short input `EINVAL`,
bad-pointer `EFAULT`, and unchanged state after faults. It retains the flags,
linger, reuse, identity, OOB, large-datagram, and `SO_ERROR` controls. Reference
and pre-change logs are in `before/`.

## Verification state

- The pre-change image `5dee9e124696020c53f318c83a9f3726de44893c580996e4457173c8c3160757`
  and its raw probe logs are preserved in `before/`.
- Focused net-core tests pass **44/44** and kernel-syscall tests pass **7/7** in
  debug and release. Touched-crate rustfmt and Clippy checks pass.
- The reference transcript is 5,413 bytes; the pre-change Rust transcript is
  intentionally different because these options are unsupported.
- Build job `5099fda9dc06` exited 0 and produced image `8b11561b…`; `verify.log.gz`
  records successful `xtask verify`. The complete normalized differential is
  **DIFF-PASS** (5,413 bytes per side), including both lowat options and all prior
  controls. Supplemental build evidence validation is preserved in
  `build-validation.txt` and `build-validation.meta`. Workspace job `a539dc2b28cd` passed **2,369 tests** across 392 result
  groups with zero failures or ignored cases and `Exit 0`; its header matches
  the four changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt`
  preserve the result. Supplemental workspace evidence validation is preserved in
  `workspace-validation.txt` and `workspace-validation.meta`. Matrix job `212266cf25e7` passed **20/20 DIFF-PASS** with
  one attempt per boot on image `8b11561b…`; all eight raw boot logs reached
  completion without a model panic. Supplemental matrix validation is preserved in
  `matrix-validation.txt` and `matrix-validation.meta`.

## Reproduction

```sh
python3 docs/evidence/smp-locking/netlink-lowat-20261231/compare_lowat.py \
  docs/evidence/smp-locking/netlink-lowat-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-lowat-20261231/rust-after.log.gz
```
