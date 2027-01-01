# Failed focused payload job c7664f7bb002

- Job state: `failed`, exit `-15` (the remaining repeated boots were deliberately stopped after two genuine PNP-gate failures). This is an incomplete failed attempt, not a passing gate.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256 `2134250fc52e3b18672a8e85a378ff36155c98a39673ae7906be8b2f9f43d9b0`; the current file has the same hash.
- Source identity: the job used the live snapshot at HEAD `672c58d8e406dd95c5234831537cada3e89f4307`. At inspection, `git diff --name-only -- rust tools tests` was empty and the index's 29 file/object entries matched the formatted workspace snapshot in `workspace-s-release.log`.
- `reg4096.runner`: `VERDICT: TIMEOUT after 180s`; the raw log ends with `FERRINUX-PANIC-MODEL: pnp resource window out of model` at line 262 and `qemu_exit=124` in `reg4096.meta`.
- `flag4096.runner`: `AMBIGUOUS (qemu exit 0 without completion marker)`; the raw log ends with the same PNP model panic at line 261 and has no `FERRINUX-INIT: done` marker. `flag4096.meta` records `qemu_exit=0`.
- The other three focused cases did not run. No `summary.txt` or full-matrix result exists; do not infer them.
- Raw evidence and hashes are preserved beside this file. `job-c7664f7bb002.log` contains the first case's `rc=3` receipt.

The image passed `xtask verify`, but payload verification is not boot parity. The PNP/root-window mismatch remains open, and the pending ROM/E820/IOAPIC source repairs require a new image and fresh boot gates.
