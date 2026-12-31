# IOPL and TSS bitmap transition — 2026-12-31

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final candidate image: `248da4fd55dfc7a8f6fc1cace86fdbdccdcc394856e9c17d3036e1eec3a47654`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.

## Implementation

The candidate adds per-task `iopl_emul` state and the `kernel_syscall`
`iopl_transition` decision path. It validates levels, preserves same-level and
lowering requests without a capability check, requires `CAP_SYS_RAWIO` only for
raises, returns `0` on success, and leaves the output level untouched on error.
The payload uses that output to update the TSS I/O bitmap rather than writing
saved user RFLAGS.

`HwTss` now includes the pinned bitmap and `mapall` arrays. `iopl_emul == 3`
selects the all-port `mapall`; other levels place the base beyond the TSS limit.
A writable copy of the GDT holds the changing TSS descriptor because the
original GDT becomes read-only during `mark_readonly`. Early `entry32` retains
the original `gdtr32`; only `load_payload_gdt` uses `gdtr32_writable`. The
additional bitmap byte is initialized to all ones and remains inside the
descriptor limit.

## Verification

- Build job `450d3ee2b9d2` and `xtask verify` pass on the image above. The raw
  build log, record, verification log, and exact Rust-input hashes are preserved.
- Workspace job `810c613014b9` passed **2,577 tests**, zero failed and zero
  ignored across 417 result groups. Its exercise receipt matches the exact final
  staged diff; the original compressed log and identity are preserved.
- Final inline release tests passed **74 tests** in 16 result groups. Task and
  syscall formatting and Clippy pass.
- Payload Clippy and a disposable `HEAD` baseline both exited `0` with 46
  warnings. Normalized diagnostic multisets match exactly:
  `new_or_increased=[]` and `removed_or_decreased=[]`.
- Probe job `abc51444b93c` passed the bounded IOPL differential: ordinary
  reference required attempt 2 after a missing-marker boot, and all other boots
  succeeded on attempt 1. Return sequences and RFLAGS IOPL bits match exactly;
  full GP/termination parity remains false. Q35 matrix job `e087ae1ff0fa` passed
  **20/20 DIFF-PASS**, with every
  case reaching the model on attempt 1 and all eight final boots completing with
  QEMU `99`; comparisons, attempts, metadata, and raw boots are under `matrix/`.

## Scope and remaining gates

The bounded differential covers raise, same-level, lowering, invalid level,
restore, and actual RFLAGS IOPL bits. It does not claim full `ioperm`, lockdown,
GP-termination, or SMP parity. The original set-ID auxv probe still has a
reference GP/panic versus candidate halt after the denied `iopl(3)`; that raw
termination difference remains open and is preserved under `experiments/`.
Failed RFLAGS-only and read-only-GDT attempts are also retained there.

Reproducers are `run_iopl_probes.py`, `compare_iopl_probes.py`, and
`iopl_probe.rs`; the ordinary and set-ID initramfs fixtures are under
`initramfs/`. The runner makes at most five attempts for a missing
`IOPL_RFLAGS=` marker or the bounded PIT-fail path and preserves every attempt
under `raw/attempts/`; persistent missing-marker results remain failures rather
than being hidden. Set `IOPL_PROBE_OUT` to select a fresh output directory.
