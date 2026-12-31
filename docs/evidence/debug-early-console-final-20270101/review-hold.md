# ABI review resolution — bounded verification complete

Static review found that the first `boot_find_option_bool` implementation
clobbered the callee-saved general registers. The pinned `setup.elf`
disassembly at `__cmdline_find_option_bool` (0x71b) confirms that it saves
`EBP`, `EDI`, `ESI`, and `EBX`, restores them on return, and uses the 32-bit
`calll`/`retl` ABI. The later setup BIOS calls do not reinitialize `%bp` via
the local `bios_zero` macro.

The correction is now applied in `rust/arch/x86/boot/setup.S`: the same
callee-saved prologue/epilogue and `calll`/`retl` form are used, while the
pinned parser's `FS` command-line segment side effect is intentionally
retained. `raw-attempts/review-hold.patch.tar.gz` and the scratch linked
disassembly record the validated change. The earlier Q35 matrix was interrupted for this source
correctness reason, not elapsed time, and is archived as unverified evidence in
`raw-attempts/q35-interrupted.tar.gz`.

Current candidate image: `b02ae32264f27fad527e6ec456b3247b53512b4b4a9e5048eae4b03014669038`.
Debug job `d126b72fb4ec` and release job `7b16fb87f732` each passed 2,628 tests
with zero ignored and no failure markers. The targeted ABI matrix passed all
quiet/parser normalized comparisons in both capture modes; `bounded-abi.log`
records the bounded scope. The enabled-early-serial probe remains a mismatch.
The first full Q35 matrix job `3c1bc874e805` failed 18/20 on the truncated
`flag256` capture and is archived as failed evidence. Retry job `bd62c8044fea`
passed **20/20 DIFF-PASS** on the same image; `reg512` used attempt 2 after one
PIT retry. Full console parity and the other recorded gates remain open.
