# getcpu — 2027-01-01

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`105272624d9c0745bc1337bb63c8844040138f06`. This is a bounded topology
syscall unit; full scheduler, SMP, and CPU-time producer work remains open.

## Contract and counterexample

Pinned `kernel/sys.c:2921-2930` reads `raw_smp_processor_id()`, writes the CPU
to `cpup` when non-null, then writes `cpu_to_node(cpu)` to `nodep` when
non-null, and returns `-EFAULT` if either `put_user` fails. The unused third
argument is ignored. A failure in one write does not suppress the other write.

The current Rust image returned `-ENOSYS` for every syscall-309 case. The pin
returned CPU 0 and node 0, accepted two null pointers, and preserved the
successful node write when the CPU pointer faulted (and vice versa). The
payload’s existing topology model establishes one node and fails loudly for
multi-node mappings rather than silently assigning every CPU to node zero.

## Implementation

- `rust/kernel/syscall/src/lib.rs` adds syscall 309 and optional-pointer sink
  dispatch, ignoring the unused argument.
- `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` uses `task::current_cpu()`
  and the established single-node topology guard. It performs independent
  checked four-byte writes in CPU-then-node order and returns `-EFAULT` after
  both attempted writes if either failed. Node lookup is lazy, so a null node
  pointer does not evaluate topology.
- A shared `write_u32_user` helper checks `access_ok` and writable init user
  pages before copying native little-endian values.

## Completed checks

From `rust/`, with `CARGO_BUILD_JOBS=24`:

- Focused syscall, timekeeping, and task tests: **116 passed, 0 failed** across
  20 targets (`focused.log`).
- Staged debug workspace `workspace.log.gz`: **2,691 passed, 0 failed, 0
  ignored** across 426 targets. Full release workspace job `d709d6e0cd20`
  also passed **2,691/0** (`workspace-release.log` and receipt).
- `cargo fmt --check` and `cargo clippy --all-targets` pass for
  `kernel-syscall`, `timekeeping`, and `task` (`fmt.log`, `clippy.log`).
- Payload host Clippy and fmt were compared with a clean committed-base
  archive. Both stop at the same host no-std panic-unwind error and emit the
  same three payload warnings; payload fmt has the same five pre-existing
  hunks. These are limitations, not new-pass claims (`clippy-payload.log`,
  `clippy-baseline.log`, `fmt-payload.log`, and `fmt-payload-baseline.log`).
- `python3 tools/tests/dependencies.py dispatch` and
  `python3 tools/tests/dependencies.py --reopen dispatch` left the affected
  row `recheck` with no register diff.

- Payload build job `c78720b84c63` and verify job `e4d98a415d63` exited 0.
  Image `dist/ferrinux-mb1-x86_64.bin` SHA256 is
  `ff361c6427d21d10fb6046a2ab7c20b44312b81ad73f7f197a0f4a0c269462c3`;
  see `build.log`, `verify.log`, and `dist/build-record-getcpu-20270101.json`.
- Matched Rust probe job `989af3a6bf90` exited 0. `differential.txt` records
  an exact match for CPU/node values, null handling, partial-fault ordering,
  and unused-argument behavior. No OPEN fields remain in this probe.

## Matrix status and remaining gaps

- Initial matrix job `1fe1d81461a6` failed 18/20 because the flag512 capture
  was truncated; its raw output is preserved in `matrix-attempt1/`.
- Focused flag512 control job `30a671c372f1` produced a complete 393-line log
  and passed both `check_meminfo` and `check_rcu_window` (`flag512-repro1.*`).
- Fresh full matrix job `5666a6cd71f5` passed **20/20 checks**, with all eight
  boots on attempt 1 and every comparison `DIFF-PASS` (`matrix-retry2/` and
  receipt). The earlier interrupted retry remains preserved in
  `matrix-retry1-attempt/` with `matrix-retry1-interrupted.txt`.
- Multi-node CPU-to-node mappings, CPU migration/hotplug, full scheduler and
  SMP behavior, and real task CPU-time/timer producers remain open. The open
  process/CPU-time sleep and `clock_gettime` fields are unchanged by this unit.
