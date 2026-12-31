# Timeout producer investigation — 2026-12-31

Status: investigation only; no timeout implementation or passing differential is
claimed. The reference probe establishes the pinned behavior and the current
Rust mismatch. The negative-second logging gate remains open.

## Pinned contract

`net/core/sock.c:363-458` implements `sock_get_timeout` and `sock_set_timeout`.
On the x86_64 native path, old and new timeout records are two signed 64-bit
fields (16 bytes). `sock_init_data_uid` initializes both timeout fields to
`MAX_SCHEDULE_TIMEOUT` at `sock.c:3801-3802`. A negative `tv_sec` stores zero
and, when the warning budget and `net_ratelimit()` permit it, emits
`sock_set_timeout: '<current->comm>' (pid <task_pid_nr(current)>) tries to set
negative timeout`. Invalid `tv_usec` returns `-EDOM` (`-33`). Positive values
are converted to jiffies with rounded-up microseconds; `MAX_SCHEDULE_TIMEOUT`
is returned as zero seconds and microseconds.

`net/core/utils.c:35-42` defines `net_ratelimit_state` with a 5*HZ interval and
burst 10, and `lib/ratelimit.c:27-104` implements the state transition. The
init task name comes from `include/linux/init_task.h:38` (`INIT_TASK_COMM`), and
PID allocation requires PID 1 for init at `kernel/pid.c:250-305`.

## Observed reference and old-Rust results

The probe uses a new AF_NETLINK/`NETLINK_KOBJECT_UEVENT` socket and covers old
and new receive/send timeout options. The reference returned success for
negative seconds, stored and returned zero, and emitted three instances of:

```
sock: sock_set_timeout: `init' (pid 1) tries to set negative timeout
```

It returned `-EDOM` for negative and 1,000,000 microsecond fields, preserved
state after those failures, rounded `1s + 500000us` to `1s + 500000us` on get,
clamped a huge timeout to zero on get, and preserved the common short, zero,
overlong, bad-pointer, and negative-length ordering. The old Rust image returned
`-ENOPROTOOPT` for the new option paths and emitted no corresponding log.
`comparison.txt` is the intentional `DIFF-FAIL`; `reference-self-comparison.txt`
is a control pass. `reference-kernel-lines.txt` preserves the raw log lines.

## Why no implementation was substituted

The payload has no live current-task `comm`/exec producer or integrated init
PID producer, and no persistent `net_ratelimit` state with jiffies and locking.
The existing task crate has PID storage for its RCU model but does not supply
the userspace init identity required by this log. `run_init` does parse the
actual `/init` ELF and enter ring 3 (`rust/arch/x86/kernel/kernel-x86-64/src/main.rs:39335-39455`),
but `task::boot_task_pool(ncpus)` only creates CPU-indexed idle slots with
`pid = i` (`main.rs:17961-17970`, `rust/kernel/task/src/lib.rs:239-280`); it
has no init-task creation, PID-1 allocation, or exec-time `comm` transition.
Thus the filename is not a substitute for the required task-lifecycle producer.
Adding a hard-coded `init`/PID string, a state-only negative-timeout success,
or an unconditional rate-limit result would violate the pinned behavior. The
larger init-task and rate-limit producers remain prerequisites.

## Evidence and reproduction

- `probe.rs` and `probe-initramfs.cpio.gz` are the static, stripped, non-PIE
  `x86_64-unknown-none` probe and its initramfs.
- `reference.log` and `rust.log` are the raw QEMU 11.1.4 serial logs and their
  metadata. The reference kernel is the immutable defconfig build at
  `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; the old Rust image is
  `43d2512d9f4ea9bfa4a14cfc618d0b15fb70aba705f34843ad8b3cbb88de4098`.
- `compare_timeout.py` checks the complete transcript and the reference log.
  The old-image comparison is expected to fail; the reference self-comparison
  passes.

```sh
python3 docs/evidence/smp-locking/timeout-producer-20261231/compare_timeout.py \
  docs/evidence/smp-locking/timeout-producer-20261231/reference.log \
  docs/evidence/smp-locking/timeout-producer-20261231/rust.log
python3 docs/evidence/smp-locking/timeout-producer-20261231/compare_timeout.py \
  docs/evidence/smp-locking/timeout-producer-20261231/reference.log \
  docs/evidence/smp-locking/timeout-producer-20261231/reference.log
```

The probe was booted with QEMU 11.1.4, q35, `cpu=qemu64`, 2048 MiB, four CPUs,
and `console=ttyS0 panic=-1 nokaslr`.

## Remaining gates

Implement real current-task comm/exec and PID publication, persistent
`net_ratelimit` state with jiffies and locking, and the 16-byte timeout get/set
ABI through live callers. General socket families, credential/user-namespace
producers, other socket options, allocation/listener RCU, and full
RCU/IRQ/online/SMP gates remain open. No general socket/sysfs, randomized CRNG,
full RCU/IRQ/online, or SMP parity is claimed.
