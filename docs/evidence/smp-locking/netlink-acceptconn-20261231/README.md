# Netlink `SO_ACCEPTCONN` — 2026-12-31

Status: the pinned netlink close-state read and set fallthrough are implemented.
The pre-change counterexample, candidate build/image verification, complete live
differential, workspace gate, and Q35 matrix gate pass.

## Counterexample and owner

Pinned `sk_getsockopt` evaluates `sk_state == TCP_LISTEN` for
`SO_ACCEPTCONN`. Netlink uses `sock_no_listen`, so its socket remains in
`TCP_CLOSE` and the result is zero. `sk_setsockopt` has no `SO_ACCEPTCONN` case
and falls through to `ENOPROTOOPT` after the common four-byte import. The
previous Rust get handler returned `ENOPROTOOPT`, and the syscall adapter did
not include this option in that import path.

The implementation adds `UserNetlinkSocket.state`, initialized to the pinned
`TCP_CLOSE` value (7), and evaluates the option against `TCP_LISTEN` (10). Sets
retain `ENOPROTOOPT`; no listen state transition or listener is invented. The
syscall adapter includes the option so short input returns `EINVAL` and a bad
pointer returns `EFAULT` before the set fallthrough.

The probe checks the initial get, a valid set, short and bad set pointers, a
two-byte get destination, a bad length pointer, and state after faults. The
zero integer's two-byte prefix changes a `0x5a`-filled get buffer to
`0x5a5a0000` (`1515847680`), while the remaining bytes stay unchanged. All
earlier socket controls are retained.

## Verification state

- The pre-change image `1bd6a53d3a1ebe48937307c1e3271adce4f4098079629f5eeea318d3236e5ea0`
  and raw reference/Rust logs are in `before/`; the baseline comparison is
  intentionally `DIFF-FAIL`.
- Focused net-core tests pass **49/49** and kernel-syscall tests pass **7/7** in
  debug and release. Net-core Clippy and rustfmt checks pass.
- Build job `699d43b066bb` exited 0 and produced image
  `da9837e95bd0099375356f7715741c90cffb01d2da3f46ec0a42e73cb2361b69`;
  `verify.log.gz` records successful `xtask verify`. Supplemental build evidence
  validation is preserved in `build-validation.txt` and `build-validation.meta`.
  The complete normalized
  reference/candidate transcript is **DIFF-PASS** at 9,555 bytes per side.
- Workspace job `6a35b8822854` passed **2,374 tests** across 392 result groups
  with zero failures or ignored cases and `Exit 0`; its header matches the four
  changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt` preserve
  the result. Supplemental workspace evidence validation is preserved in
  `workspace-validation.txt` and `workspace-validation.meta`. Q35 matrix job `2896e210b31c` passed **20/20 DIFF-PASS** with one
  attempt per boot on image `da9837e9…`; all eight raw boot logs reached
  completion without a model panic. Supplemental matrix validation is preserved in
  `matrix-validation.txt` and `matrix-validation.meta`.

## Remaining boundary

This covers only the bounded netlink close-state option. A real listen/accept
path, other socket families, general socket/sysfs behavior, and the broader
SMP/RCU gates remain open. This is not a claim of general socket or SMP parity.
