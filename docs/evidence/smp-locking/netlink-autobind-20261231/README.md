# Netlink autobind collision fallback — 2026-12-31

Status: **bounded deterministic collision fallback implemented with live,
workspace and Q35 matrix evidence; not Linux CRNG or general SMP parity**.
The active `smp` obligation remains `recheck`.

## Source-derived contract and counterexample

Pinned `netlink_autobind` (`net/netlink/af_netlink.c:801-835`) first tries the
current task TGID. After a collision it chooses a negative rover in
`[S32_MIN, -4097]`, assigns `portid = rover--`, and retries lookup/insertion on
`EADDRINUSE`. `netlink_bind` calls this path for `nl_pid = 0`
(`af_netlink.c:1053-1062`); connect and sendmsg have the same autobind
requirement (`af_netlink.c:1117-1119` and `1891-1895`). Explicit nonzero port
IDs instead use `netlink_insert` and retain `EADDRINUSE` on collision.

The previous Rust `NetlinkSockets::user_bind` tried only TGID 1 and returned
`EADDRINUSE` when that ID was occupied. The distinguishing input is two sockets
bound with `nl_pid = 0` after port ID 1 is occupied. Pinned Linux returned
`AUTOBIND_FIRST=0` and `AUTOBIND_SECOND=0`; the previous Rust image returned
`AUTOBIND_FIRST=0` and `AUTOBIND_SECOND=-98`. The original probe, initramfs,
and raw logs are preserved in `superseded/`.

The owner is `NetlinkSockets` in `rust/net/core/src/families.rs`; the repaired
operation is `user_bind` in `rust/net/core/src/uevent.rs`, reached through the
init syscall bind adapter and the connect/sendmsg autobind callers.

## Bounded implementation and entropy limit

The implementation tries TGID 1, then searches deterministic negative port IDs,
checking both existing uevent listeners and bound userspace sockets. It retries
occupied negative candidates and wraps only after `i32::MIN`, avoiding signed
underflow. The public rover field is normalized at the helper boundary so zero
or positive values cannot produce nonnegative autobind IDs. Explicit-port
collisions still return `EADDRINUSE`. Tests cover first and repeated collisions,
negative-candidate retry, wraparound, close/reuse, explicit collisions, and
out-of-range rover state.

This is deliberately a deterministic model, not Linux CRNG parity. The bounded
init-task model uses TGID 1; general task/TGID behavior, randomized entropy,
concurrent insertion races, and full SMP behavior remain open. A direct RDRAND
userspace probe on the pinned QEMU CPU raises `invalid opcode` in the reference;
the Rust probe timed out and is not used as evidence of a working entropy
source. Probe source, initramfs, exits, and raw logs are in `entropy/`. No
`get_random_bytes` producer or usable RDRAND call site was invented.

The first candidate's rover underflow and the second candidate's public-state
edge were caught by regressions. Their logs and diffs are preserved under
`superseded/candidate-1/` and `superseded/candidate-2/`.

## Verification state

- Build job `18dfbbf2f225` exited 0. `build.log`, `build-record.json`, and
  `build-inputs.txt` record image
  `853d27db392d31eebb595f464b064978c4c589d675622e5c97d84aa43afa3be4`
  and the tested staged inputs. `verify.log.gz` records successful `xtask verify`.
- Focused `net-core` `userspace_uevent` tests pass **31/31** in debug and release;
  changed-file rustfmt and Clippy checks pass.
- The normalized live differential is `DIFF-PASS`: both autobind calls return 0,
  the unicast controls match, the raw 49-byte payload is identical, and no panic,
  invalid-opcode trap, or stale `AUTOBIND_SECOND=-98` marker is present.
- Workspace job `8edcbd94ca62` exited 0. The original `RUN-autobind.log.gz`
  contains 392 result groups: **2,354 passed, 0 failed, 0 ignored**, and `Exit
  0`; its header matches the current staged Rust object IDs. `workspace-job.log`
  preserves the wrapper result.
- Matrix job `52bdd7b3213e` exited 0: **20/20 DIFF-PASS**, with one attempt per
  boot and no retries. All eight raw logs reached completion without a model
  panic; every metadata file names the image above. `matrix-job.log` and
  `matrix-logs.tar.gz` preserve comparisons, attempts, raw logs and metadata.

## Remaining gates

This unit does not close randomized CRNG selection, general socket families and
options, sysfs delivery, large user datagram storage, listener RCU/teardown, or
full RCU/IRQ/online/SMP gates. Large datagrams also need an owned allocation and
lifetime design: `BootMem` exists, but `NetlinkSockets` has no allocator owner,
and enlarging the inline arrays would create large stack objects.
