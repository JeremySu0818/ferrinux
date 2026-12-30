# Netlink `SO_OOBINLINE` option — 2026-12-31

Status: bounded `SO_OOBINLINE` set/get support with the existing identity and
`SO_ERROR` paths preserved. The active `smp` obligation remains `recheck`;
other socket options, sysfs, CRNG, listener RCU, and other SMP gates remain open.

## Counterexample and owner

Pinned `sk_setsockopt` requires a four-byte input for `SO_OOBINLINE`, imports the
value, and stores `value != 0` in `SOCK_URGINLINE`; `sk_getsockopt` returns that
boolean through the shared option-copy path. The previous Rust handler returned
`ENOPROTOOPT` for this option. `UserNetlinkSocket::oob_inline` now owns the
boolean state, `NetlinkSockets::user_set_socket_option` performs the normalized
store, and `InitSyscallSink::set_socket_option` preserves short-length and
bad-pointer ordering. Netlink's existing `MSG_OOB` rejection is unchanged.

The preserved probe checks initial zero, set/get one, clear/get zero, nonzero
normalization to one, short input `EINVAL`, and bad-pointer `EFAULT`, then repeats
the identity and `SO_ERROR` checks. Reference and pre-change logs are in `before/`.

## Verification state

- The pre-change image `ee387f96bffb78c1802605e1a03e9e474dd1b16fb726d25554cfab621e9aa17b`
  and its raw probe logs are preserved in `before/`.
- Focused net-core tests pass **39/39** and kernel-syscall tests pass **7/7** in
  both debug and release. Touched-crate rustfmt and Clippy checks pass; payload
  diagnostics remain at the existing baseline.
- Build job `420c47190950` exited 0 and produced image `a148343b…`; `verify.log.gz`
  records successful `xtask verify`. The combined normalized differential is
  **DIFF-PASS** (1,220 bytes per side), including all OOB, identity, and `SO_ERROR`
  checks. Workspace job `013cebb067ba` passed **2,362 tests** across 392 result
  groups with zero failures or ignored cases and `Exit 0`; its header matches
  the four changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt`
  preserve the result. Matrix job `195211bff77d` passed **20/20 DIFF-PASS** with
  one attempt per boot on image `a148343b…`; all raw logs reached completion
  without a model panic.

## Reproduction

```sh
python3 docs/evidence/smp-locking/netlink-oob-20261231/compare_oob.py \
  docs/evidence/smp-locking/netlink-oob-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-oob-20261231/rust-after.log.gz
```
