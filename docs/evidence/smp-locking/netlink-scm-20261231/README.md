# Netlink SCM socket options — 2026-12-31

Status: the pinned `SO_PASSCRED` boolean state and `SO_PASSPIDFD`/`SO_PASSRIGHTS`
rejections are implemented. The pre-change counterexample, candidate build/image
verification, complete live differential, workspace gate, and Q35 matrix gate
pass.

## Counterexample and owner

Pinned `sk_may_scm_recv` permits `AF_NETLINK`, so `SO_PASSCRED` stores the
normalized `valbool` in `sk_scm_credentials` and getsockopt reads it. In contrast,
`SO_PASSPIDFD` and `SO_PASSRIGHTS` require `sk_is_unix`; netlink is not AF_UNIX,
so both generic operations return `EOPNOTSUPP`. The previous Rust handlers
returned `ENOPROTOOPT` for all three and the syscall adapter did not include them
in the common four-byte set-import path.

The implementation adds `UserNetlinkSocket.scm_credentials`, initialized false,
with pinned boolean normalization. PIDFD and rights return `EOPNOTSUPP` without
adding state. All three options use the existing four-byte import, preserving
short-input `EINVAL` and bad-pointer `EFAULT` ordering. Failed gets leave value
and length unchanged.

The probe checks initial/set/clear/nonzero/negative `SO_PASSCRED` transitions,
short and bad pointers, and equivalent get/set/short/bad-pointer cases for PIDFD
and rights. The `0x5a`-filled failed-get buffer remains `0x5a5a5a5a`
(`1515870810`). All earlier socket controls are retained.

## Verification state

- The pre-change image `da9837e95bd0099375356f7715741c90cffb01d2da3f46ec0a42e73cb2361b69`
  and raw reference/Rust logs are in `before/`; the baseline comparison is
  intentionally `DIFF-FAIL`.
- Focused net-core tests pass **50/50** and kernel-syscall tests pass **7/7** in
  debug and release. Net-core Clippy and rustfmt checks pass.
- Build job `b5060da6f57a` exited 0 and produced image
  `4eec840a2eb4c067efa1b23f424607a61b9669f52e2a1af56e5a7cc783a7d097`;
  `verify.log.gz` records successful `xtask verify`. Supplemental build evidence
  validation is preserved in `build-validation.txt` and `build-validation.meta`.
  The complete normalized
  reference/candidate transcript is **DIFF-PASS** at 10,575 bytes per side.
- Workspace job `772fca25463f` passed **2,375 tests** across 392 result groups
  with zero failures or ignored cases and `Exit 0`; its header matches the four
  changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt` preserve
  the result. Supplemental workspace evidence validation is preserved in
  `workspace-validation.txt` and `workspace-validation.meta`. Q35 matrix job
  `11f772e37c5c` passed **20/20 DIFF-PASS** with one attempt per boot on image
  `4eec840a…`; all eight raw boot logs reached completion without a model panic.
  Supplemental matrix validation is preserved in `matrix-validation.txt` and
  `matrix-validation.meta`.

## Remaining boundary

This covers socket-option state and errors only. Ancillary `SCM_CREDENTIALS`
delivery, pidfd/rights support for AF_UNIX, general socket/sysfs behavior, and
the broader SMP/RCU gates remain open. This is not a claim of general socket or
SMP parity.
