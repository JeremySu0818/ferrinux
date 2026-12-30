# Netlink socket identity options — 2026-12-31

Status: bounded `SO_TYPE`, `SO_PROTOCOL`, and `SO_DOMAIN` getsockopt support,
with the existing `SO_ERROR` path preserved. The active `smp` obligation remains
`recheck`; general socket options, sysfs, CRNG, listener RCU, and other SMP gates
remain open.

## Counterexample and owner

Pinned `sk_getsockopt` returns `sk_type`, `sk_protocol`, and `sk_family` through
the same length and copy path as `SO_ERROR`. The previous Rust handler accepted
only `SO_ERROR` and returned `ENOPROTOOPT` for the three identity options.
`NetlinkSockets::user_socket_option` now reads those values from the existing
`UserNetlinkSocket` record; `InitSyscallSink::get_socket_option` retains the
pinned import, clamp, copy, and length-write ordering.

The preserved probe uses a `SOCK_RAW`/`NETLINK_KOBJECT_UEVENT` socket. Reference
returns type 3, protocol 15, and domain 16; the pre-change image returned `-92`
for each. The probe also repeats the complete `SO_ERROR` overflow, clearing,
short-length, and bad-pointer checks.

## Verification state

- The pre-change image `98483bb2b0f5f86da01a004668d74b2dd30b79ebe0267daf37beefc7255a8f58`
  and its raw probe logs are preserved in `before/`.
- Focused net-core tests pass **38/38** and kernel-syscall tests pass **7/7** in
  both debug and release. Touched-crate rustfmt and Clippy checks pass; payload
  diagnostics remain at the existing baseline.
- Build job `141b7e83b657` exited 0 and produced image `ee387f96…`; `verify.log.gz`
  records successful `xtask verify`. The combined normalized differential is
  **DIFF-PASS** (980 bytes per side), including all identity and `SO_ERROR` checks.
- Workspace job `c4aaee39248e` passed **2,361 tests** across 392 result groups
  with zero failures or ignored cases and `Exit 0`; its header matches the four
  changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt` preserve
  the result. Matrix job `ec56035ba1ea` passed **20/20 DIFF-PASS** with one
  attempt per boot on image `ee387f96…`; all raw logs reached completion without
  a model panic.

## Reproduction

```sh
python3 docs/evidence/smp-locking/netlink-socket-identity-20261231/compare_socket_identity.py \
  docs/evidence/smp-locking/netlink-socket-identity-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-socket-identity-20261231/rust-after.log.gz
```
