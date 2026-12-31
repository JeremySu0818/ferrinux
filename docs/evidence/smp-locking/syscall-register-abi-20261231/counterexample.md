# x86-64 syscall register ABI counterexample

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Branch and owner

Pinned `arch/x86/entry/entry_64.S:49-80,100-166` constructs a full syscall
register frame and restores the user registers on return. The Rust owner is
`syscall_entry` in `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.
Its saved dispatcher array is `[nr, rdi, rsi, rdx, r10, r8, r9]`, but the old
stub discarded that entire array after `syscall_dispatch_struct`; only `r8`,
`r9`, `rcx`, and `r11` were restored from the user frame. Consequently the
dispatcher could leak its own register values to userspace.

## Distinguishing input and predictions

The probe performs a valid one-byte `write` with distinct values in `r10`,
`r8`, and `r9`, then records all six argument registers and the return value.
The reference must preserve every input register; the old candidate was
predicted to return with dispatcher-clobbered values, especially `r10` and the
write arguments.

The same-input primary probe has SHA-256
`c7d4a155a54072dde0ed01ed53d79ef73c433bb3a18c9f4c34195ee110d6e163`.
Before the fix, the candidate reported `RDX=00000000000003f8` and
`R10=0000000000000001`, while the reference reported `RDX=1` and
`R10=4444444444444444`. After the fix, both report `RDX=1` and
`R10=4444444444444444`; `RDI`, `R8`, `R9`, and `RET` also match. The primary
logs are `before/` and `after/legacy/`.

A second probe adds `EXP`, the expected address of the write buffer. Both
final logs satisfy `RSI == EXP`, and both preserve `R10=4444444444444444`,
`R8=5555555555555555`, and `R9=6666666666666666`. Its SHA-256 is
`4701e802d02151abf6e2e4114849e0fdd6caafb943207d9e54c3d93d29750f77`.
Absolute pointer values are not compared between kernels.

## Failure attempts and evidence boundary

The initial `getpid` sentinel probe was not a valid reference control because
it produced no reference report. The first valid-write writer also truncated
its report on short writes. Those attempts are retained under `discarded/`
and are not counted as passes. The readable primary and pointer-control logs
are the accepted evidence.

This is a bounded register-return ABI fix, not closure of the complete
`dispatch` obligation. Full syscall behavior, devtmpfs, process address
spaces, complete initial-stack auxv/randomization, and SMP/RCU/IRQ gates
remain open.
