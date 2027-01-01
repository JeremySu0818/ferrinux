# Dynamic per-CPU backend build — 2027-01-01

Job `8318a39d14f8` exited `0` on the live snapshot at HEAD
`f2a9a103f22c113d19c2b61581534084f6472712`. The staged Rust inputs were the
files under `rust/mm/percpu`, `rust/mm/slub`, `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`,
`rust/mm/slub/Cargo.toml`, and `rust/Cargo.lock`; no later Rust edits were made
before the build completed.

The raw build log is `build-job.log`; the xtask record is `build-record.json`.
The image verifier completed with exit `0` and is preserved in `verify.log`.
Image hashes are in `image.sha256`:

- image `7802167c02299d33b961e64a0cad6620d6ef72aa0925754d91c8a3ad2515967e`
- payload `b77abac0cf5dcd7f3d39612eb3a431950e75901f978e966ad5d83978bf2b250e`
- stub `0911ae1bd09fe6e3a2f11e96c5119f5754a7b0b083be4db195a9bd7ac5290bef`

This establishes the build and image-format checks only. Focused Q35 dynamic
allocation, differential, SMP, NPROC, and remaining allocator gates are still
open.

## Final candidate and verification index

- Final build `feb59830cdb7`: image `b69b6c97eb723fe02a6f76e280af914101eb3d86bb8e538fceb447d2a6cbe1ec`, verified in `final2-build/`.
- Final debug/release jobs `da695140e722` and `abdd91801093`: 2,657 tests each, zero failures or skips.
- Final first-area witness `61d7bb4f843b`: bits `36..43`, `free_bytes` `0x7f70` → `0x7f50`, normal `NPROC:done`; see `final2-live/`.
- Final Q35 matrix `913aee4914b3`: 20/20 `DIFF-PASS`, every boot on attempt 1; see `matrix-final2/`.
- The earlier matrix `ddbd6a94139a` passed 19/20 with `reg4096` timing out; focused reproduction `f364891e61d4` passed and is retained in `reg4096-focused/`.

Full `.data..percpu` contents, new-chunk/population paths, NPROC parity, and live SMP remain open.
