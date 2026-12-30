# Netlink reuse socket options — 2026-12-31

Status: bounded `SO_REUSEADDR` and `SO_REUSEPORT` set/get support with the
existing identity, OOB, and `SO_ERROR` paths preserved. The active `smp`
obligation remains `recheck`; other socket options, sysfs, CRNG, listener RCU,
and other SMP gates remain open.

## Counterexample and owner

Pinned `sk_setsockopt` imports a four-byte integer and normalizes boolean
options with `valbool`. `SO_REUSEADDR` stores that boolean in `sk_reuse`;
`SO_REUSEPORT` rejects enabling it with `EOPNOTSUPP` when `sk_is_inet` is false,
while zero is accepted. `sk_getsockopt` returns the corresponding fields. The
previous Rust handler returned `ENOPROTOOPT` for both options.
`UserNetlinkSocket` now owns `reuseaddr` and `reuseport`, and
`NetlinkSockets::user_set_socket_option` performs the pinned branches.
`InitSyscallSink::set_socket_option` retains the existing short-length and
bad-pointer ordering.

The probe checks initial zero, set/get one, clear/get zero, nonzero and negative
normalization, short input `EINVAL`, bad-pointer `EFAULT`, and unchanged state
after faults. `SO_REUSEPORT` nonzero and negative values return `EOPNOTSUPP`
and leave the flag zero. A neighboring collision control verifies that
`SO_REUSEADDR` does not make netlink port-ID insertion reusable. Reference and
pre-change logs are in `before/`.

## Verification state

- The pre-change image `a148343ba3bc33a5be7b38ba1cd75956b1dcbacc2760dafefbdd4a9082e0db1a`
  and its raw probe logs are preserved in `before/`.
- Focused net-core tests pass **41/41** and kernel-syscall tests pass **7/7** in
  both debug and release. Touched-crate rustfmt and Clippy checks pass; payload
  diagnostics remain at the existing baseline.
- Build job `454f4983a8c4` exited 0 and produced image `e9a1bcbf…`; `verify.log.gz`
  records successful `xtask verify`. The complete normalized differential is
  **DIFF-PASS** (2,361 bytes per side), including all reuse, collision, identity,
  OOB, large-datagram, and `SO_ERROR` checks.
- Workspace job `cecec6e0a600` passed **2,364 tests** across 392 result groups
  with zero failures or ignored cases and `Exit 0`; its header matches the four
  changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt` preserve
  the result. Matrix job `fff59ded782b` passed **20/20 DIFF-PASS** with one
  attempt per boot on image `e9a1bcbf…`; all eight raw boot logs reached
  completion without a model panic.

## Reproduction

```sh
python3 docs/evidence/smp-locking/netlink-reuse-20261231/compare_reuse.py \
  docs/evidence/smp-locking/netlink-reuse-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-reuse-20261231/rust-after.log.gz
```
