# x86-64 syscall register ABI — bounded milestone

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Candidate image: `0f4314a6b1563d00777cb7875cafddc55fa725d3781c464f41e07e99b54de100`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.

## What changed

`syscall_entry` now restores `rdi`, `rsi`, `rdx`, and `r10` from the saved
syscall argument array while retaining the dispatcher's `rax` result. The
existing user-frame restoration of `r8`, `r9`, `rcx`, and `r11` is unchanged.
This matches the pinned full-register return behavior without changing the
syscall dispatcher or its argument layout.

## Focused differential

The primary before/after probe uses the same initramfs and append line on
Q35 with four CPUs. The old candidate returned `RDX=00000000000003f8` and
`R10=0000000000000001`; the reference returned `RDX=1` and
`R10=4444444444444444`. The fixed candidate matches the reference for
`RDI`, `RDX`, `R10`, `R8`, `R9`, and `RET`. A second probe independently
checks `RSI == EXP` on both sides and confirms all six argument registers.
See `differential.json`, `counterexample.md`, and the raw logs under `before/`,
`after/legacy/`, and `after/`.

## Verification

- Payload build job `b013b5e3a348`: exit 0; image and build record verified.
- `xtask verify dist/ferrinux-mb1-x86_64.bin`: passed (`verify.log`).
- Workspace job `4033634e50fa`: **2,560 passed, zero failed, zero ignored**;
  exact staged-input snapshot and original log digest verified.
- Q35 matrix job `9936947cdf74`: **20/20 DIFF-PASS**, eight first-attempt
  boots, no retries; all completion markers and QEMU exit `99` verified.
- Target-aware payload Clippy candidate and `HEAD` baseline both exited 0
  with 46 warnings and identical normalized diagnostic multisets.
- `cargo fmt --check -p kernel-x86-64` reports the same pre-existing
  differences on both trees after path/line normalization. The host-only
  Clippy `no_std` panic-unwind failure is preserved in `lint/clippy-host.log`;
  no unrelated debt was changed.

## Honest absences

This does not close the complete `dispatch` obligation. Full syscall behavior,
devtmpfs, process address spaces, initial-stack auxv/filename/platform/random
strings and stack randomization, and the recorded SMP/RCU/IRQ gates remain
open. Discarded probe attempts are retained separately and are not passes.
