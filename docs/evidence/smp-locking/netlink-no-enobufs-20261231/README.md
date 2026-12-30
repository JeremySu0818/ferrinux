# Netlink `NETLINK_NO_ENOBUFS` bounded queue overflow — 2026-12-31

Status: the bounded option and listener congestion transitions are implemented
in the live userspace netlink path. The final workspace gate passed 2,387 tests,
image `ba341b4c…` passes `xtask verify`, and the complete live differential is
`DIFF-PASS` at 1,617 bytes per side. Matrix rerun `99097cc7f767` passed 20/20
(one `reg256` PIT retry); the first matrix failure is archived. This is not a
claim of exact `sk_rcvbuf`/truesize accounting, general unicast or ACK overflow
behavior, general socket/sysfs, or SMP parity; active `smp` remains `recheck`.

## Source-derived contract and counterexample

Pinned `netlink_setsockopt` maps option 5 to `NETLINK_F_RECV_NO_ENOBUFS` using
the common unsigned-int import. A short input imports zero; a nonzero value
sets the flag and clears `NETLINK_S_CONGESTED`, while zero leaves congestion
unchanged (`net/netlink/af_netlink.c:1678-1751`). Get returns a four-byte 0/1
record with the same outer length and fault rules as the other flags
(`af_netlink.c:1754-1828`).

`netlink_overrun` writes `sk_err = ENOBUFS` and reports an error only on the
first transition into congestion when the option is clear. Every dropped
delivery still increments the drop counter. Enabling the option clears
congestion but does not clear an already pending `sk_err`
(`af_netlink.c:351-371,1725-1730`). `netlink_rcv_wake` clears congestion only
when the receive queue is empty (`af_netlink.c:363-371,2020-2022`).

The scratch probe binds a group-1 receiver and sends 512 valid 1024-byte
kernel-uevent requests without receiving between sends. The preserved
pre-change reference/candidate runs are in `before/`:

- With NO_ENOBUFS enabled, the reference returns data and leaves `SO_ERROR`
  zero across repeated overflows. The old Rust image rejects the option with
  `-ENOPROTOOPT`, returns `-ENOBUFS` from the first receive, and reports 105
  on the second error read.
- With the default option, the reference reports 105 on the first overflow,
  zero after clearing `SO_ERROR`, and zero on another overflow while the
  queue remains congested. Draining to an empty receive rearms the next error
  to 105.
- Enabling the option while congested preserves an already pending error but
  clears congestion; disabling it allows the next overflow to report 105.

The old Rust image instead reports 105 for `CONGESTED_REPEAT` and rejects the
enable/disable operations. `counterexample.md` records the derivation and raw
log locations.

## Implementation

- `UserNetlinkSocket` carries `no_enobufs`; the bound listener mirrors that
  flag and owns the bounded `congested` state. Bind and set/get paths preserve
  the socket/listener state without allocating group storage.
- `UeventListener::overrun` implements the first-transition error rule and
  leaves drop accounting with the broadcast caller. The existing fixed
  `UEVENT_QUEUE_LEN` queue is deliberately not represented as exact Linux
  receive-memory accounting.
- Receive wrappers apply `netlink_rcv_wake` only on paths reaching the pinned
  `out` label. The wake follows the scatter/gather sink copy, including a
  copy-fault exit, and does not clear congestion for a nonempty queue.
- Focused regressions cover option normalization, drop preservation,
  repeated overflow after `SO_ERROR` is cleared, partial receives, empty
  receive rearming, enable/disable transitions, and a failing sink on the
  last queued datagram.

## Verification state

- Focused net-core `userspace_uevent`: **62/62 passed** in debug and release.
  Direct-listener `uevent_cells`: **2/2 passed** in debug and release.
  Full crate checks: net-core **79/79**, kernel-syscall **7/7** in debug and release.
  Kernel-syscall `syscall_cells`: **7/7 passed** in debug and release.
- Final workspace job `b9b547831906` exited `0`: **2,387 passed, 0 failed,
  0 ignored** across 392 result groups. `RUN-workspace-final.log.gz`,
  `workspace-final-inputs.txt`, and `workspace-final-job.log` preserve the raw
  result and HEAD/pin/staged-input identity. A full release workspace run also
  passed 2,387 tests (`workspace-release-full.log`). The earlier 2,386-test
  snapshot is retained under `superseded/` and is not final evidence.
- Net-core and target Clippy/rustfmt checks pass with the payload's existing
  warnings. Final logs are `clippy-net-core-final.log`,
  `clippy-target-final.log`, and `rustfmt-final.log`. The first build attempt
  failed because a relative `--record`
  path was resolved beneath `dist/`; its log and receipt are preserved under
  `build-failed/`. Build job `5f61f870c765` then exited `0` with an absolute
  record path and produced image `ba341b4ced7eb3f741f582a25a04028e36a20afefa4f5c5be414a8fe4b181d75`.
  `build.log`, `build-record.json`, `build-inputs.txt`, and `verify.log`
  preserve the build and successful image verification.
- The preserved pre-change comparison is intentionally `DIFF-FAIL` under
  `before/`. The complete final reference/candidate transcript is
  **DIFF-PASS** at **1,617 bytes per side**; `comparison.txt` and the raw
  `reference-after.log.gz`/`rust-after.log.gz` preserve it. Matrix job
  `99097cc7f767` exited `0`: **20/20 DIFF-PASS**. All eight final logs completed
  with the expected image; `reg256` required one permitted PIT retry and every
  other boot succeeded on attempt 1. `matrix-job.log`, `matrix-attempts.txt`,
  `matrix-inputs.txt`, `matrix-validation.txt`, and `matrix-logs.tar.gz` preserve
  the result. The first failure and fresh controls are under `matrix-failed/`.

## Reproduction

```sh
cargo test --locked -p net-core --test userspace_uevent
cargo test --release --locked -p net-core --test userspace_uevent
python3 docs/evidence/smp-locking/netlink-no-enobufs-20261231/compare_no_enobufs.py \
  docs/evidence/smp-locking/netlink-no-enobufs-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-no-enobufs-20261231/before/rust.log.gz
```

The probe is a static, stripped, non-PIE `x86_64-unknown-none` init packed as
`probe-initramfs.cpio.gz`. Recorded boots use QEMU 11.1.4, q35, `cpu=qemu64`,
2048 MiB, four CPUs, and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

This unit covers only the bounded listener queue-full and congestion state
transitions through the existing kernel-uevent broadcast caller. Exact
`sk_rcvbuf`/truesize accounting, runtime netns sysctls, general unicast and ACK
overflow behavior, broadcast-send-error returns, blocking waits, allocation
failure/vmalloc fallback, listener RCU/teardown, general socket families and
sysfs, randomized CRNG, and the remaining RCU/IRQ/online/SMP gates stay open.
