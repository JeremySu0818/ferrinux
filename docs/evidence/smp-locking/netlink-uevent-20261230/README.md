# Userspace uevent netlink subset — 2026-12-30

Status: **partial implementation with live differential evidence; not a general
socket/sysfs or SMP completion claim**. The active `smp` obligation remains
`recheck`.

## Implemented path

The ring-3 init syscall dispatcher now routes `close`, `socket`, `bind`,
`sendmsg`, and `recvmsg` to the payload sink. The bounded net-core path supports
`AF_NETLINK`/`NETLINK_KOBJECT_UEVENT` with `SOCK_RAW` or `SOCK_DGRAM`, fd
allocation and reuse, group-mask binding, one contiguous iovec sent to kernel
port 0, request-flagged netlink messages, group-1 queued reception, truncation
metadata, and close cleanup. `KobjectTable` owns the `SEQNUM` append and its
failure ordering. Other socket families/protocols, connected or multicast
destinations, multiple iovecs, blocking wait queues, and randomized autobind
collision fallback remain explicit open work. General sysfs file operations and
sysfs uevent show/store are not implemented by this unit.

The unchanged baseline returned `SOCKET=-38` for the probe. The candidate
returns a real fd and delivers the request through the production ring-3
syscall path; no device or expected MODALIAS is synthesized.

## Candidate and checks

- Build job `5e52d5cfcb0a` exited 0. `build.log` and `build-record.json` record
  image `e9b2d995bbb2239bcccfb203ccdbb22009f1426a90a4c69a8ec192293b9745ad`.
- Final full locked workspace job `4ef2f8a12f09` exited 0: **2,292 passed, 0
  failed, 0 ignored** across 392 result groups. `workspace.log.gz` is the raw log.
  The staged-input `--exercise` rerun also passed 2,292 tests and produced the
  original `RUN.log`. `workspace.log.gz` and `verify.log.gz` preserve the raw
  outputs. An earlier attempt (`5ad7435dc452`) exposed an existing
  shared-`RELEASES` kobject test race; its log is retained as
  `workspace-failed.log`, and the focused serial and fresh parallel controls
  passed.
- `verify.log.gz` records a successful `xtask verify` for the same image.
- Focused `net-core`, `kernel-syscall`, and `kobject` Clippy checks passed;
  payload Clippy also exited 0. An isolated baseline Clippy attempt was blocked
  by temporary-target disk quota (`baseline-clippy-quota.log`), so no baseline
  diagnostic-equivalence claim is made.
- Final Q35 matrix job `6f132f4475bf` exited 0: **20/20 DIFF-PASS**, with one
  attempt and one completion marker per boot. `matrix.log`,
  `matrix-attempts.txt`, `image.sha256`, and `matrix-logs.tar.gz` preserve the
  result and raw logs.

## Live differential

`reference.log.gz` and `rust.log.gz` are the byte-preserved serial logs from the
same two-message ring-3 probe. `baseline-rust.log.gz` preserves the old
`SOCKET=-38` counterexample. `probe.rs` is the probe source and `compare.py`
is the independent comparison program; `comparison.txt` is its output.

Both kernels returned `SOCKET=3`, `BIND=0`, and `SEND=49`/`SEND2=49`, and
reported source `AF_NETLINK`, port 0, group 1. After normalizing only the
absolute `SEQNUM` value, both received payloads match. The reference sequence
is 1015 then 1016; the Rust sequence is 89 then 90. Each kernel increments by
one. The absolute offset reflects the existing boot-event model difference and
is **not** claimed to be byte-identical boot history. Close/fd-reuse regressions
are host-tested; this differential does not claim a live close probe.

## Remaining gates

General userspace socket and sysfs delivery, multi-iovec and connected
messages, blocking listener waits, randomized autobind collisions, complete
listener/RCU lifecycle, auxiliary production, multi-ID ACPI/OF MODALIAS,
other CPU vendor/family and heterogeneous AP paths, full RCU/IRQ/online
behavior, type-2, and the other SMP gates remain open. The fixed-Q35
auxiliary probe remains under
`docs/evidence/smp-locking/auxiliary-producer-20261230/`; it found no real
auxiliary producer and does not close that gate for other configurations.
