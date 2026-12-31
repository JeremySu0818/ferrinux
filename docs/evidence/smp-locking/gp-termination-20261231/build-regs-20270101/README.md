# User-#GP register-dump candidate build

Job `c622c7ea6ec8` passed with exit 0. The candidate image is
`9560c02c48843d4dd8d14dfa9a697cfefde10358fea0a7d82c3671bbbe0a717b`.
The raw build log, job record, and build record are retained here.

The build compiled the new `x86-dumpstack` library and the `no_std` payload,
completed the image round-trip, and produced the image hash above.
`cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin` passed,
including the image round-trip and boot-header checks. The payload retained the
same eight pre-existing warnings as the preceding candidate; no new warning
class was introduced.

Focused `x86-dumpstack` debug and release tests each passed 3 tests, and its
Clippy check passed. The `x86_64-unknown-none` payload check passed. A payload
`clippy --all-targets` attempt is retained as `clippy.log`; it fails on the
pre-existing `main.rs:41618` redundant-comparison error, so this is not a clean
payload lint claim. The full workspace gate is recorded separately in
`../workspace-regs-20270101/`.

The exact set-ID differential remains **DIFF-FAIL for full parity**; see
`../probe-regs-20270101/`. The initial-stack SP, RBX/R14 values, CPU/hardware/
call-trace records, core dumps, CLI/STI fixup, and general VMA semantics remain
open. The Q35 matrix passed 20/20 with `reg256` on attempt 2 after one PIT
retry; see `../matrix-regs-20270101/`.
