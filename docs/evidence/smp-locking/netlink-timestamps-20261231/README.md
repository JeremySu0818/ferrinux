# Socket `SO_TIMESTAMP`/`SO_TIMESTAMPNS` bounded flag state — 2026-12-31

Status: the four old/new receive-timestamp options and their generic set/get
routing are implemented in the live AF_NETLINK socket path. Focused tests and
lint checks pass, and workspace job `cf895a73034c` passed 2,396 tests. Candidate
image `644de867ac90…` passes `xtask verify`, and the complete live differential
is `DIFF-PASS` at 4,281 bytes per side. Matrix job `ac64910687cc` passed 20/20
with no retries. This is a per-socket flag-state and generic ABI claim only.
Global timestamp enablement, `SO_TIMESTAMPING` records and PHC binding,
timestamp generation, and ancillary delivery remain open; general socket
behavior and SMP parity also remain open; active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `include/uapi/asm-generic/socket.h:109-115` defines old options 29/35
and new options 63/64. The shared helper at `net/core/sock.c:828-853` updates
`SOCK_RCVTSTAMP` and `SOCK_RCVTSTAMPNS`; a nonzero value also sets
`SOCK_TSTAMP_NEW` to the old/new selector and enables `SOCK_TIMESTAMP`. A zero
value clears the receive and nanosecond flags but retains `SOCK_TSTAMP_NEW` and
`SOCK_TIMESTAMP`. The set branches are at `sock.c:1430-1435`, and the distinct
get predicates are at `sock.c:1832-1848`: old timestamp requires receive &&
!new && !nanoseconds; new timestamp requires receive && new (nanoseconds do not
suppress it); old nanoseconds requires nanoseconds && !new; new nanoseconds
requires nanoseconds && new. The common four-byte import and generic get
length/fault rules are at `sock.c:1196-1220` and `sock.c:2173-2180`.

The baseline probe checks the default, old/new and nanosecond transitions,
disable/re-enable history, nonzero and negative `valbool`, a three-byte set, bad
set/get pointers, a two-byte get, and a negative length. The reference confirmed
every predicted transition. The old Rust image returns `-ENOPROTOOPT` for these
options. `counterexample.md` and `before/` preserve the derivation, probe, image,
and raw logs; the pre-change comparison is intentionally `DIFF-FAIL`, while the
reference self-comparison passes.

The separate global operation is visible at `net/core/dev.c:2394-2452`:
`net_enable_timestamp`/`net_disable_timestamp` update static-key and workqueue
state. It is not substituted by this per-socket model and remains an explicit
gate.

## Implementation

- `UserNetlinkSocket` carries `rcv_tstamp`, `rcv_tstamp_ns`, `tstamp_new`, and
  `timestamp`, all initialized false.
- `set_timestamp_flags` applies the pinned helper transition, including the
  disable behavior that retains the format and `SOCK_TIMESTAMP` flags.
- `user_socket_option` implements the four pinned get predicates through the
  existing generic get path, including prefix-copy and `optlen` write-back.
- The x86 generic set adapter accepts options 29, 35, 63, and 64 with the same
  four-byte import, short-length, and fault behavior as the other options.
- A focused regression covers all four reachable receive/format combinations,
  disable persistence, nonzero/negative `valbool`, per-socket independence, and
  invalid level/option handling. The live probe covers the complete transition
  sequence and generic short/fault cases.

## Verification state

- Focused net-core `userspace_uevent`: **71/71 passed** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings; logs are preserved beside this file. The target diagnostic multiset
  matches the preceding SO_SELECT_ERR_QUEUE baseline, with no new error.
- Workspace job `cf895a73034c` exited `0`: **2,396 passed, 0 failed, 0 ignored**
  across 392 result groups. `RUN-workspace.log.gz`, `workspace-inputs.txt`, and
  `workspace-job.log` preserve the raw result and HEAD/pin/staged-input identity.
- Build job `547c7864664b` exited `0` and produced image
  `644de867ac90fd789904c57591698f6c51cf515b70353cd4c5fe81249be395a0`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log` preserve
  the build and successful image verification.
- The complete live differential is `DIFF-PASS` at 4,281 bytes per side
  (`comparison.txt` and raw after-logs), including every old/new and nanosecond
  transition, short set/get, pointer faults, and negative length. The reference
  self-comparison also passes.
- Matrix job `ac64910687cc` exited `0`: **20/20 DIFF-PASS**, with all eight
  final logs completed on attempt 1 and no retries. Every raw log and metadata
  record identifies the verified image. `matrix-job.log`, `matrix-job.json`,
  `matrix-attempts.txt`, `matrix-inputs.txt`, `matrix-validation.txt`, and
  `matrix-logs.tar.gz` preserve the result and input identity.

## Reproduction

```sh
cd rust
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
cd ..
python3 docs/evidence/smp-locking/netlink-timestamps-20261231/compare_timestamps.py \
  docs/evidence/smp-locking/netlink-timestamps-20261231/reference-after.log.gz \
  docs/evidence/smp-locking/netlink-timestamps-20261231/rust-after.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only the four old/new receive-timestamp option flag states and
their generic ABI behavior. Global timestamp enablement and its workqueue/
static-key state, `SO_TIMESTAMPING` records and PHC binding, timestamp
generation, and ancillary delivery remain open, as do error-queue selection and
delivery (including `EPOLLPRI`), filter attachment/detachment, buffer-lock
enforcement and other `sk_userlocks` producers, priority ancillary delivery,
exact receive-memory accounting, general socket families and sysfs, allocation
failure/vmalloc fallback, listener RCU/teardown, randomized CRNG, SO_PRIORITY
credentials, and the remaining RCU/IRQ/online/SMP gates.
