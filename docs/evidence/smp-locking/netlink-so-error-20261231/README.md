# Netlink `SO_ERROR` getsockopt — 2026-12-31

Status: bounded `getsockopt(SOL_SOCKET, SO_ERROR)` implementation with live
reference differential evidence. The active `smp` obligation remains `recheck`.
General socket options, sysfs, CRNG, listener RCU, and other SMP gates remain
open.

## Source-derived contract and counterexample

Pinned `sk_getsockopt` reads the four-byte `optlen` first, rejects negative
lengths, computes `SO_ERROR` by taking and clearing `sk_err`, copies at most four
bytes, and writes the clamped length back. A value-copy fault therefore clears
the error but does not write `optlen`. The previous Rust syscall table had no
`getsockopt` (55) route and returned `ENOSYS`.

The preserved probe uses kernel-originated group-1 uevent broadcasts to create
a real listener overflow. User-to-user unicast overflow is not used because it
does not set Linux `sk_err`. Reference results include positive `SO_ERROR=105`
once, zero on the next read, successful receive after clearing, negative-length
`EINVAL`, bad-pointer `EFAULT`, and a two-byte output containing `69 00` with
length 2. The pre-change Rust image returned `ENOSYS` for these operations.

## Implementation owner

`InitSyscallSink::get_socket_option` in
`rust/arch/x86/kernel/kernel-x86-64/src/main.rs` performs the user-memory import
and copy ordering. `NetlinkSockets::user_socket_error` takes and clears the
listener's pending error and returns its positive errno. `kernel-syscall` routes
syscall 55 with a default `ENOSYS` boundary for unimplemented sinks.

## Verification state

- Build job `b6787d121105` exited 0. `build.log` and `build-record.json` record
  image `98483bb2b0f5f86da01a004668d74b2dd30b79ebe0267daf37beefc7255a8f58`;
  `verify.log.gz` records successful `xtask verify`.
- Focused net-core tests pass **37/37** and kernel-syscall tests pass **7/7** in
  both debug and release. Touched-crate rustfmt and Clippy checks pass; payload
  diagnostics remain at the existing baseline.
- The final normalized probe transcript is **DIFF-PASS** (831 bytes on each
  side), covering initial state, negative and bad lengths, overflow and clearing,
  post-clear progress, short output, and bad-value clearing. `comparison.txt`
  and raw logs are included. The raw receive length is sequence-dependent due to
  the pre-existing boot-time SEQNUM offset; the probe uses a boolean progress
  observation for that unrelated field rather than hiding a length mismatch.
- Final workspace job `69e7e6f55ce5` passed **2,360 tests** across 392 result
  groups with zero failures or ignored cases and `Exit 0`. Its header matches
  the final staged inputs, including the rustfmt-updated syscall test file.
  `RUN-workspace-final.log.gz` and `workspace-final-inputs.txt` preserve it.
- Matrix job `bffc70f3cc82` passed **20/20 DIFF-PASS** with one attempt per boot
  on image `98483bb2…`; all raw logs reached completion without a model panic.
  The later test-only rustfmt change does not alter the payload image.

## Reproduction

```sh
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 docs/evidence/smp-locking/netlink-so-error-20261231/compare_so_error.py \
  docs/evidence/smp-locking/netlink-so-error-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-so-error-20261231/rust-after.log.gz
```
