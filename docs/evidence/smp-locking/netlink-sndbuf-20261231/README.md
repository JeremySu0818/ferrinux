# Netlink `SO_SNDBUF` — 2026-12-31

Status: the pinned per-socket send-buffer normalization and live send-limit path
are implemented. The pre-change counterexample, candidate build/image
verification, complete live differential, workspace gate, and Q35 matrix gate
pass.

## Counterexample and owner

Pinned `sk_setsockopt` handles `SO_SNDBUF` by converting the signed input to
`u32`, clamping to `sysctl_wmem_max`, applying the signed `INT_MAX/2` clamp,
doubling, and taking the `SOCK_MIN_SNDBUF` minimum. It also sets
`SOCK_SNDBUF_LOCK` and calls `sk_write_space`. `netlink_sendmsg` then rejects a
message when `len > sk_sndbuf - 32`.

The previous Rust socket record had no `sk_sndbuf` state and the send path used
the constant default. The new `UserNetlinkSocket.sndbuf` and `userlocks` fields
own that state, and `user_sendmsg_scattered` reads the per-socket value after
autobind. The initial x86_64 layout derives `SOCK_MIN_SNDBUF=4608`; see
`layout.md`.

The decisive probe sets `SO_SNDBUF=0`, then sends 8,192 bytes. The pinned result
is `EMSGSIZE` because `8192 > 4608-32`; the old Rust result was a successful
8,192-byte send. Raising the option to 8,192 makes the normalized value 16,384,
and the same datagram must succeed and be received intact from port ID 200.
The probe also covers zero/one, doubling, maximum and over-maximum clamps,
negative and extreme inputs, short/bad pointers, and unchanged state after
faults. All earlier socket controls are retained.

## Verification state

- The pre-change image `4cb3ab426986a2daaf0e920e1a271c202ebc2b77a55a25915805b1dba193b332`
  and raw reference/Rust logs are in `before/`; the baseline comparison is
  intentionally `DIFF-FAIL`.
- Focused net-core tests pass **47/47** and kernel-syscall tests pass **7/7** in
  debug and release. Net-core Clippy and rustfmt checks pass.
- Build job `b4d0e22db21f` exited 0 and produced image
  `34318890b915f12a9c23d86315341a8c1fd6941827e20f870a531ec8ee5f778a`;
  `verify.log.gz` records successful `xtask verify`. Supplemental build evidence
  validation is preserved in `build-validation.txt` and `build-validation.meta`.
  The complete normalized
  reference/candidate transcript is **DIFF-PASS** at 8,661 bytes per side.
- Workspace job `19db0c771fe4` passed **2,372 tests** across 392 result groups
  with zero failures or ignored cases and `Exit 0`; its header matches the four
  changed Rust inputs. `RUN-workspace.log.gz` and `workspace-inputs.txt` preserve
  the result. Supplemental workspace evidence validation is preserved in
  `workspace-validation.txt` and `workspace-validation.meta`. Q35 matrix job `0de21b121ea6` passed **20/20 DIFF-PASS** with one
  attempt per boot on image `34318890…`; all eight raw boot logs reached
  completion without a model panic. Supplemental matrix validation is preserved in
  `matrix-validation.txt` and `matrix-validation.meta`.

## Remaining boundary

The implementation uses the pinned initial `sysctl_wmem_max=4194304`. No live
netns sysctl producer exists yet, so runtime `wmem_max`/`wmem_default` mutation,
write-space wakeup behavior, `SO_RCVBUF`, force variants, general socket/sysfs,
and the broader SMP/RCU gates remain open. This is not a claim of general socket
or SMP parity.
