# Netlink getsockname/getpeername — 2026-12-31

Status: **bounded netlink name lookup and user-address copy implemented with
live, workspace and Q35 matrix evidence**. This does not claim general
socket, sysfs, large-datagram, CRNG, or SMP parity. The active `smp` obligation
remains `recheck`.

## Source-derived contract and counterexample

Pinned `netlink_getname` (`net/netlink/af_netlink.c:1131-1152`) always returns a
12-byte `sockaddr_nl`: the local port ID and group mask, or the saved connected
destination for `peer=1`. `do_getsockname` and `__sys_getsockname`
(`net/socket.c:2192-2238`) then call `move_addr_to_user` (`net/socket.c:277-305`).
That helper reads the user length, clamps the copy to the true address length,
writes the true length for nonnegative input, rejects negative lengths with
`EINVAL`, and permits a null address when the clamped length is zero. The true
length write precedes a later address-copy fault.

The previous Rust dispatch had no getname syscall or sink operation and returned
`ENOSYS`. The preserved probe binds port 100 with group 1, queries local and
unconnected peer names, connects to port 200 with group 2, and checks short,
negative, zero, and bad-fd cases. Linux returned the expected addresses and
length behavior; Rust returned `-38` for every getname call. The original probe,
initramfs, exits, and raw logs are in `superseded/`.

The owner is `InitSyscallSink` in `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`
and the socket state in `NetlinkSockets`; `NetlinkSockets::user_getname` supplies
the address without changing socket state.

## Implementation and verification

- `SYS_GETSOCKNAME=51` and `SYS_GETPEERNAME=52` route through the kernel-syscall
  sink with default `ENOSYS` behavior for unimplemented sinks.
- The payload helper validates the fd before reading the user length, preserves
  negative-length and zero-length behavior, writes the true 12-byte length before
  copying, and checks the clamped user extent immediately before the copy.
- Focused net-core tests pass **32/32** in debug and release, including local,
  connected, disconnected, and invalid-fd names. Kernel-syscall tests pass **7/7**
  in both profiles. Target Clippy passes with the payload's existing warnings.
- Build job `269c48e0e577` exited 0. `build.log`, `build-record.json`, and
  `build-inputs.txt` record image
  `f2b49b01378304114c233f21457893d16f8c9ac1619e89dbc4e5410fb3b806ee`;
  `verify.log.gz` records successful `xtask verify`.
- Workspace job `7bb66eb50504` exited 0. `RUN-getname.log.gz` contains 392 result
  groups: **2,355 passed, 0 failed, 0 ignored**, and `Exit 0`; its header matches
  the five staged Rust inputs. `workspace-job.log` preserves the wrapper result.
- The explicit getname differential is `DIFF-PASS`: the complete probe transcript
  matches after only CRLF normalization, including short-copy, negative-length,
  zero-length, and bad-fd results. Reference QEMU exit is 0; Rust exits 99 through
  the expected isa-debug-exit path after `GETNAME-PROBE:done`.
- The autobind-getname differential is also `DIFF-PASS`: both autobind calls and
  both getname calls succeed, the first port ID is 1, and each second port ID is
  unique and negative. Linux produced unsigned `2504202512` (signed
  `-1790764784`); Rust produced unsigned `4294963199` (signed `-4097`). The exact
  49-byte unicast payload still matches. This comparison permits the randomized
  reference value rather than requiring identical port IDs.
- Matrix job `a92caa618e22` exited 0: **20/20 DIFF-PASS**, with one attempt per
  boot and no retries. All eight raw logs reached completion without a model
  panic; every metadata file names the image above. `matrix-job.log` and
  `matrix-logs.tar.gz` preserve comparisons, attempts, raw logs, and metadata.

## Reproduction

```sh
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 compare_getname.py reference.log rust.log
python3 compare_autobind_getname.py autobind-reference.log autobind-rust.log
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-getname-20261231
```

Decompress the `.log.gz` artifacts before running the comparison scripts.

## Remaining gates

This unit does not close general socket families/options, sysfs show/store and
synthetic events, large user datagram ownership, listener RCU/teardown, randomized
CRNG selection, or full RCU/IRQ/online/SMP gates. Large datagrams still require an
owned allocation and lifetime design; the inline queue must not simply be
enlarged.
