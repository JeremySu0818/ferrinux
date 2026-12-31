# Initial exec-stack auxv — bounded milestone

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final candidate image: `74b6910a22c7a344f88c64c5da372d74a020a0f38e385d7987029b87ae0bbed4`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.

## What changed

`rust/fs/binfmt-elf` now has an explicit `StackAux` metadata path. It copies the
filename, envp, and argv strings before `arch_align_stack`, then copies platform,
base-platform, and optional random bytes. It emits optional auxv entries in the
pinned order with checked pointer arithmetic and failure-atomic preflight.
The original `build_initial_stack` wrapper retains its historical subset and
ordering for existing callers.

`exec_init_file` now supplies the selected init filename, current credentials,
boot CPU capabilities, the computed signal-frame size, the x86-64 platform
string, and ABI-derived rseq values. VDSO, secure-exec, CRNG bytes, and a real
stack-randomization offset remain absent rather than being synthesized.

## Focused differential

The clean `norandmaps` probe compares the reference and candidate without
confusing stack randomization with auxv construction. The candidate emits 19
producer-backed entries. After removing only `AT_SECURE`, `AT_RANDOM`, and
`AT_SYSINFO_EHDR` from the reference, the key order and all scalar values match,
including `AT_HWCAP`, `AT_MINSIGSTKSZ`, `AT_CLKTCK`, IDs, and rseq values.
`EXECFN=/init` and `PLATFORM=x86_64` match, and pointer order and the
post-argv alignment relation are checked. Both sides also have the same
9-byte final `STACK_ROUND` gap, recorded in `after/final/layout-check.json`.
See `differential.json` and `after/final/`; the superseded build's probe is
retained under `after/initial/`.

## Verification completed

- Final payload build job `7e4aa9384113`: exit 0; image `74b6910a…`, build
  record, raw log, and exact three-file staged snapshot verified.
- Eleven focused `elf_cells` tests pass in debug and release, including full
  auxv order, string pointers, alignment, rseq layout, and failure atomicity.
- Final `xtask verify dist/ferrinux-mb1-x86_64.bin`: passed (`verify-final.log`).
- Workspace job `f5e641d26d75`: **2,564 passed, zero failed, zero ignored**;
  exact staged-input snapshot and original log digest verified.
- Q35 matrix job `caec05b5b958`: **20/20 DIFF-PASS**. `flag2048` reached the
  model on attempt 3 after two PIT retries; all other boots succeeded on attempt
  1. Raw comparisons, attempts, and boot logs are preserved under `matrix/`.
- Target-aware payload Clippy candidate and `HEAD` baseline both exited 0
  with 46 warnings and identical normalized diagnostic multisets. Formatting
  differences match after path/line normalization; the host-only `no_std`
  Clippy failure is preserved in `lint/clippy-host.log`.

## Remaining gates

Full auxv parity, VDSO/secure-exec/CRNG producers, nonzero stack randomization,
general VFS exec, and the recorded SMP/RCU/IRQ gates remain open. The earlier
build and lint attempts are preserved as superseded evidence, not passes for
the final image. PIT retries are reported separately from the 20/20 result.
