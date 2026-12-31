# Netlink `SO_BROADCAST` and `SO_KEEPALIVE` — 2026-12-31

Status: bounded four-byte boolean set/get support is implemented and verified. This
does not claim netlink broadcast delivery, keepalive timer behavior, general
socket/sysfs parity, or any SMP completion. The active `smp` obligation remains
`recheck`.

## Counterexample and owner

Pinned `sk_setsockopt` imports a four-byte integer and stores `valbool` for both
options; `sk_getsockopt` returns the corresponding socket flag through the
shared copy path. The previous Rust handler returned `ENOPROTOOPT` for both.
`UserNetlinkSocket` now owns independent `broadcast` and `keepalive` booleans,
and the existing syscall adapter handles their four-byte import and copy order.

The probe checks initial zero, set/get one, clear/get zero, nonzero and negative
normalization, short input `EINVAL`, bad-pointer `EFAULT`, and unchanged state
after faults. It retains the linger, reuse, identity, OOB, large-datagram, and
`SO_ERROR` controls. Reference and pre-change logs are in `before/`.

## Verification state

- The pre-change image `00220dc5cc79c11fed5b4ae0eaeb2ac841c5f897de0483fe864e7c3611f9f22c`
  and its raw probe logs are preserved in `before/`.
- Focused net-core tests pass **43/43** and kernel-syscall tests pass **7/7** in
  debug and release. Touched-crate rustfmt and Clippy checks pass.
- The reference transcript is 4,578 bytes; the pre-change Rust transcript is
  intentionally different because these options are unsupported.
- Build job `6400be820eee` exited 0 and produced image `5dee9e12…`; `verify.log.gz`
  records successful `xtask verify`. The complete normalized differential is
  **DIFF-PASS** (4,578 bytes per side), including both new options and all prior
  controls. Workspace job `6e02d516a637` passed **2,368 tests** across 392 result
  groups with zero failures or ignored cases and `Exit 0`; its header matches
  the four changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt`
  preserve the result. Matrix job `5d102f025210` passed **20/20 DIFF-PASS** with
  one attempt per boot on image `5dee9e12…`; all eight raw boot logs reached
  completion without a model panic. Supplemental archive validation is preserved
  in `matrix-validation.txt` and `validation.meta`.

## Reproduction

```sh
python3 docs/evidence/smp-locking/netlink-flags-20261231/compare_flags.py \
  docs/evidence/smp-locking/netlink-flags-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-flags-20261231/rust-after.log.gz
```
