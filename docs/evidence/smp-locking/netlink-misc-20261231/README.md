# Netlink `SO_DONTROUTE` and `SO_NO_CHECK` — 2026-12-31

Status: bounded four-byte boolean set/get support is implemented and verified. This
does not claim route-cache reset, checksum behavior, general socket/sysfs parity,
or SMP completion. The active `smp` obligation remains `recheck`.

## Counterexample and owner

Pinned `sk_setsockopt` stores `valbool` for both options; `sk_getsockopt` returns
the corresponding socket flag through the shared copy path. The previous Rust
handler returned `ENOPROTOOPT` for both. `UserNetlinkSocket` now owns independent
`dont_route` and `no_check` booleans, and the existing syscall adapter handles
their four-byte import and copy order. The pinned `SO_DONTROUTE` branch also
calls `sk_dst_reset`; no netlink destination-cache producer was found in the
pinned netlink path. Route-cache behavior for other families remains outside
this bounded claim.

The probe checks initial zero, set/get one, clear/get zero, nonzero and negative
normalization, short input `EINVAL`, bad-pointer `EFAULT`, and unchanged state
after faults. It retains the lowat, flags, linger, reuse, identity, OOB,
large-datagram, and `SO_ERROR` controls. Reference and pre-change logs are in
`before/`.

## Verification state

- The pre-change image `8b11561bac0068b2cce9144d6fb658eca5360fb01754d05da76cf3077a27199a`
  and its raw probe logs are preserved in `before/`.
- Focused net-core tests pass **45/45** and kernel-syscall tests pass **7/7** in
  debug and release. Touched-crate rustfmt and Clippy checks pass.
- The reference transcript is 6,583 bytes; the pre-change Rust transcript is
  intentionally different because these options are unsupported.
- Build job `6253831d67a1` exited 0 and produced image `bfa97c4e…`; `verify.log.gz`
  records successful `xtask verify`. The complete normalized differential is
  **DIFF-PASS** (6,583 bytes per side), including both misc options and all prior
  controls. Supplemental build evidence validation is preserved in
  `build-validation.txt` and `build-validation.meta`. Workspace job `a97f19b050c5` passed **2,370 tests** across 392 result
  groups with zero failures or ignored cases and `Exit 0`; its header matches
  the four changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt`
  preserve the result. Supplemental workspace evidence validation is preserved in
  `workspace-validation.txt` and `workspace-validation.meta`. Matrix job `26bcea1521e5` passed **20/20 DIFF-PASS** with
  one attempt per boot on image `bfa97c4e…`; all eight raw boot logs reached
  completion without a model panic. Supplemental matrix validation is preserved in
  `matrix-validation.txt` and `matrix-validation.meta`.

## Reproduction

```sh
python3 docs/evidence/smp-locking/netlink-misc-20261231/compare_misc.py \
  docs/evidence/smp-locking/netlink-misc-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-misc-20261231/rust-after.log.gz
```
