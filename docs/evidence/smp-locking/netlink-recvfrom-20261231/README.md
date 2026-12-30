# Netlink recvfrom — 2026-12-31

Status: **bounded single-buffer recvfrom implemented with live, workspace and
Q35 matrix evidence**. This does not claim general socket, sysfs, large-datagram,
CRNG, or SMP parity. The active `smp` obligation remains `recheck`.

## Source-derived contract and counterexample

Pinned `__sys_recvfrom` (`net/socket.c:2306-2339`) imports the destination buffer
before fd lookup, receives into it, and only then calls `move_addr_to_user` for
an optional source address. A null address ignores `addr_len`. For a nonnull
address, the helper clamps the source-address copy, writes the true 12-byte
length for nonnegative input, rejects negative lengths with `EINVAL`, and permits
zero length without copying. An address-copy error replaces the byte-count
result even though the datagram was already consumed. `MSG_TRUNC` preserves the
full datagram length in the return value.

The previous Rust dispatch had no recvfrom operation and returned `ENOSYS`.
The corrected probe shows Linux returning 49 with source family 16 and the
sender's port ID, preserving the source buffer tail on a short address copy,
and returning the expected negative-length, bad-pointer, bad-buffer, bad-fd, and
truncation results. The original probe, initramfs, exits, and raw logs are in
`superseded/`.

The owner is `InitSyscallSink` in `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.
`SingleBufferMessage` implements the destination sink, `recvfrom_buffer` routes
through `user_recvmsg_into`, and the shared `move_addr_to_user` helper handles
the optional source address.

## Implementation and verification state

- `SYS_RECVFROM=45` routes through the kernel-syscall sink with default `ENOSYS`
  behavior for unimplemented sinks. Buffer range validation happens at import;
  mapped-page validation remains at the actual sink copy.
- Focused net-core tests pass **34/34** in debug and release; kernel-syscall
  tests pass **7/7** in both profiles. Target Clippy passes with the payload's
  existing warnings.
- Build job `9b87ef2322fa` exited 0. `build.log`, `build-record.json`, and
  `build-inputs.txt` record image
  `87c0f74ff2434485570f83f15f5945bb33edc4b9eb4601ea45e2965b123d07aa`;
  `verify.log.gz` records successful `xtask verify`.
- Workspace job `1e2db4c1965f` exited 0. `RUN-recvfrom.log.gz` contains 392
  result groups: **2,357 passed, 0 failed, 0 ignored**, and `Exit 0`; its header
  matches the three staged Rust inputs. `workspace-job.log` preserves the wrapper
  result.
- The complete recvfrom differential is `DIFF-PASS`, including source-address
  copies, post-error queue state, bad buffers, and `MSG_TRUNC`. The sendto,
  getname, autobind/unicast, and full membership controls also remain
  `DIFF-PASS` on this image.
- Matrix job `f53b594e939f` exited 0: **20/20 DIFF-PASS**, with one attempt per
  boot and no retries. All eight raw logs reached completion without a model
  panic; every metadata file names the image above. `matrix-job.log` and
  `matrix-logs.tar.gz` preserve comparisons, attempts, raw logs, and metadata.

## Reproduction

```sh
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 compare_recvfrom.py reference.log rust.log
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-recvfrom-20261231
```

Decompress the `.log.gz` artifacts before running the comparison script.

## Remaining gates

This unit does not close general socket families/options, sysfs show/store and
synthetic events, large user datagram ownership, listener RCU/teardown,
randomized CRNG selection, or full RCU/IRQ/online/SMP gates. Large datagrams
still require an owned allocation and lifetime design; the inline queue must not
simply be enlarged.
