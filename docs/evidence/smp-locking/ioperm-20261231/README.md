# Unshared `ioperm` and TSS bitmap transition — 2026-12-31

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final candidate image: `b21f397e95a53c8453a2ef29412cf1f1b3cfe184ffad18d7dad58ed66656c649`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.

## Implementation

The candidate adds a lazily allocated, unshared per-task I/O permission bitmap.
Range validation covers overflow and zero-length requests. The first enabling
call allocates with `try_reserve`; allocation failure returns `-ENOMEM` without
changing the old owner or TSS. Bit set/clear operations, dirty-byte recomputation,
and global sequence updates follow the pinned `ksys_ioperm` order. Disabling with
no bitmap returns `0` without allocation. When every permission is denied, the
owner is released and the TSS base is invalidated.

TSS publication selects `mapall` for `iopl_emul == 3`, the active per-task bitmap
otherwise, and an invalid base when no bitmap exists. Saved user RFLAGS are not
modified. A writable GDT copy holds runtime descriptor updates; early boot and AP
pointers remain unchanged. Bitmap sharing/fork copy-on-write, lockdown, GP
termination, and SMP migration remain open and fail closed rather than being
modeled through aliases.

## Verification

- Build job `e1453fa30db9` and `xtask verify` pass on the image above. The raw
  build log, record, verification log, and exact Rust-input hashes are preserved.
- Workspace job `7c0efd2862d7` passed **2,582 tests**, zero failed and zero
  ignored across 418 result groups, with an exact staged-diff exercise receipt.
- Final release tests passed **79 tests** in 17 result groups. Task and syscall
  formatting and Clippy pass.
- Payload Clippy and a disposable `HEAD` baseline both exited `0` with 46
  warnings. Normalized diagnostic multisets match exactly:
  `new_or_increased=[]` and `removed_or_decreased=[]`.
- Probe job `cda5aa082792` passed the bounded unshared-`ioperm` differential on
  attempt 1 for every boot. Return sequences, unprivileged denials, RFLAGS, and
  the bitmap-driven `out 0x501` match exactly. Q35 matrix job `40873ec22a9f`
  passed **20/20 DIFF-PASS**,
  with every case on attempt 1 and all eight final boots completing with QEMU
  `99`; comparisons, attempts, metadata, and raw boots are under `matrix/`.

## Reproducers and remaining gates

`run_ioperm_probes.py` and `compare_ioperm_probes.py` run ordinary and set-ID
variants with at most five attempts for a missing `IOPL_RFLAGS=` marker or the
bounded PIT-fail path; every attempt is preserved under `raw/attempts/`, and
persistent missing-marker results remain failures. The probe checks
zero-length and overflow rejection, enable/disable/re-enable, last-port handling,
unprivileged denial, and an `out 0x501` driven by the per-task bitmap. Fixtures
are under `initramfs/`; set `IOPERM_PROBE_OUT` to select a fresh output directory.

Full bitmap sharing/fork copy-on-write, lockdown checks, CLI/STI fixup, GP
signal/panic termination, and SMP TSS migration remain open obligations. The
original set-ID auxv probe's reference GP/panic versus candidate halt is preserved
as a separate raw termination gap.
