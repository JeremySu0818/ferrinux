# Q35 matrix for the GP register-dump candidate

Job `e25a4178db63` passed with exit 0: **20/20 checks** on image
`9560c02c48843d4dd8d14dfa9a697cfefde10358fea0a7d82c3671bbbe0a717b`.

`reg256` reached the model on attempt 2 after one documented PIT-flake timeout;
its first raw log and runner receipt are retained. Every other boot reached the
model on attempt 1. All 20 comparison files report `DIFF-PASS`, all eight final
boot logs contain the init completion sentinel, and their metadata binds the
same image hash. The complete matrix output, comparisons, attempts, raw logs,
metadata, QEMU logs, and job record are retained here.

This is a boot-matrix result, not a claim of full user-#GP parity. The exact
set-ID differential in `../probe-regs-20270101/` remains **DIFF-FAIL** for the
initial-stack SP/RBX/R14 values, missing CPU/hardware/call-trace records, and
the open core-dump, CLI/STI, and general VMA gates.
