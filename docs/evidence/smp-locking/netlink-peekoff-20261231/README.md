# Netlink `SO_PEEK_OFF` — 2026-12-31

Status: the pinned netlink `EOPNOTSUPP` behavior and syscall error ordering are
implemented. The pre-change counterexample, candidate build/image verification,
complete live differential, workspace gate, and Q35 matrix gate pass.

## Counterexample and owner

Pinned `sk_setsockopt` handles `SO_PEEK_OFF` by calling `sock->ops->set_peek_off`
when present and returning `EOPNOTSUPP` otherwise. `sk_getsockopt` performs the
same callback-presence check and returns `EOPNOTSUPP` before producing a value.
The pinned `netlink_ops` table has no `set_peek_off` member. The previous Rust
handlers returned `ENOPROTOOPT`, and the syscall adapter did not include this
option in its common four-byte set-import path.

The implementation adds the option number and returns `EOPNOTSUPP` from both
net-core handlers. Sets still pass through the existing four-byte length and
user-pointer import, so a short input returns `EINVAL` and a bad pointer returns
`EFAULT` before the unsupported-operation result. Failed gets return before the
value copy or output-length write, leaving both caller fields unchanged. No
peek-offset state or callback is invented.

The probe checks valid zero and negative sets, gets before and after those sets,
short and bad set pointers, a two-byte get destination, a bad length pointer,
and state after faults. The `0x5a`-filled get buffer remains `0x5a5a5a5a`
(`1515870810`) on every failed get. All earlier socket controls are retained.

## Verification state

- The pre-change image `34318890b915f12a9c23d86315341a8c1fd6941827e20f870a531ec8ee5f778a`
  and raw reference/Rust logs are in `before/`; the baseline comparison is
  intentionally `DIFF-FAIL`.
- Focused net-core tests pass **48/48** and kernel-syscall tests pass **7/7** in
  debug and release. Net-core Clippy and rustfmt checks pass.
- Build job `ea502f781850` exited 0 and produced image
  `1bd6a53d3a1ebe48937307c1e3271adce4f4098079629f5eeea318d3236e5ea0`;
  `verify.log.gz` records successful `xtask verify`. Supplemental build evidence
  validation is preserved in `build-validation.txt` and `build-validation.meta`.
  The complete normalized
  reference/candidate transcript is **DIFF-PASS** at 9,208 bytes per side.
- Workspace job `d4a607dd6e04` passed **2,373 tests** across 392 result groups
  with zero failures or ignored cases and `Exit 0`; its header matches the four
  changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt` preserve
  the result. Supplemental workspace evidence validation is preserved in
  `workspace-validation.txt` and `workspace-validation.meta`. Q35 matrix job `e5544969a4a4` passed **20/20 DIFF-PASS** with one
  attempt per boot on image `1bd6a53d…`; all eight raw boot logs reached
  completion without a model panic. Supplemental matrix validation is preserved in
  `matrix-validation.txt` and `matrix-validation.meta`.

## Remaining boundary

This establishes only netlink's pinned unsupported-operation result. Peek-offset
support for socket families with a real `set_peek_off` callback, general
socket/sysfs behavior, and the broader SMP/RCU gates remain open. This is not a
claim of general socket or SMP parity.
