# Netlink sendto — 2026-12-31

Status: **bounded single-buffer sendto implemented with live, workspace and Q35
matrix evidence**. This does not claim recvfrom, general socket,
sysfs, large-datagram, CRNG, or SMP parity. The active `smp` obligation remains
`recheck`.

## Source-derived contract and counterexample

Pinned `__sys_sendto` (`net/socket.c:2246-2281`) imports the user buffer before
fd lookup, then copies a nonnull address with `move_addr_to_kernel`
(`net/socket.c:249-257`). A null address uses the connected destination. A
nonnull address with `addr_len == 0` also uses that destination because
`msg_namelen` remains zero. Negative or overlong addresses fail with `EINVAL`;
short nonzero addresses are copied before netlink rejects them with `EINVAL`.
The single-segment iterator clamps to `MAX_RW_COUNT` and checks `access_ok` at
import, while mapped-page faults remain at the actual copy.

The previous Rust dispatch had no sendto operation and returned `ENOSYS` for
valid sends. The corrected probe shows Linux returning 49 and delivering for
null, explicit, negative-null-length, and zero-address-length cases, plus the
expected short/long address, bad-fd, zero-length-buffer, and bad-destination
errors. The original probe, initramfs, exits, and raw logs are in `superseded/`.
The first probe incorrectly placed the fourth syscall argument in `rcx` instead
of `r10`; that ABI-buggy attempt and its logs are also preserved.

The owner is `InitSyscallSink` in `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`;
`SingleBufferMessage` supplies the safe contiguous source and `sendto_buffer`
routes through the existing `user_sendmsg_scattered` operation.

## Implementation and verification

- `SYS_SENDTO=44` routes through the kernel-syscall sink with default `ENOSYS`
  behavior for unimplemented sinks. The payload imports the buffer before fd
  lookup, resolves null/zero-length destinations through the saved connection,
  and preserves short/long address and copy-fault ordering.
- Focused net-core tests pass **34/34** in debug and release; kernel-syscall
  tests pass **7/7** in both profiles. Target Clippy passes with the payload's
  existing warnings.
- Build job `a545d4a5feca` exited 0. `build.log`, `build-record.json`, and
  `build-inputs.txt` record image
  `9514a3e1a7ab9a8b8d8f24ed032325e75db0c5fe1878d0aafeb139666b81d517`;
  `verify.log.gz` records successful `xtask verify`.
- Workspace job `e46c05f61ce2` exited 0. `RUN-sendto.log.gz` contains 392 result
  groups: **2,357 passed, 0 failed, 0 ignored**, and `Exit 0`; its header matches
  the three staged Rust inputs. `workspace-job.log` preserves the wrapper result.
- The complete sendto transcript is `DIFF-PASS` after removing only kernel
  timestamp records. The autobind/unicast control, complete getname transcript,
  autobind unique-negative-port-ID comparison, and full membership/precedence
  transcript also remain `DIFF-PASS` on this image.
- Matrix job `001263f9a8be` exited 0: **20/20 DIFF-PASS**, with one attempt per
  boot and no retries. All eight raw logs reached completion without a model
  panic; every metadata file names the image above. `matrix-job.log` and
  `matrix-logs.tar.gz` preserve comparisons, attempts, raw logs, and metadata.

## Reproduction

```sh
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
python3 compare_sendto.py reference.log rust.log
TMPDIR=/tmp/opencode FERRINUX_QEMU=/home/jeremy/ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64 \
  bash tools/tests/run_matrix.sh netlink-sendto-20261231
```

Decompress the `.log.gz` artifacts before running the comparison script.

## Remaining gates

This unit does not close recvfrom, general socket families/options, sysfs
show/store and synthetic events, large user datagram ownership, listener
RCU/teardown, randomized CRNG selection, or full RCU/IRQ/online/SMP gates. Large
datagrams still require an owned allocation and lifetime design; the inline
queue must not simply be enlarged.
