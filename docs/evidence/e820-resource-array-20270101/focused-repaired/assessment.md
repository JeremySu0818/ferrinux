# Failed repaired boot job 9148ec79c9f7

- Job state: `failed`, exit `-15` (the wait was stopped after the raw log reached the PNP model panic). This is an incomplete failed attempt, not a passing gate.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256 `35150cb36e6ca10815180a7959a21afcfc04707438887d3f2a8de125d689bf8c`; the current file has the same hash.
- Source identity: live snapshot at HEAD `672c58d8e406dd95c5234831537cada3e89f4307`. At inspection, `git diff --name-only -- rust tools tests` was empty and the index's 29 file/object entries matched `workspace-t-release.log`.
- `reg4096.runner`: `AMBIGUOUS (qemu exit 0 without completion marker)`; `reg4096.meta` records `qemu_exit=0`.
- Raw serial log: `FERRINUX-PANIC-MODEL: pnp resource window out of model` at line 261; no `FERRINUX-INIT: done, requesting orderly shutdown` marker.
- No remaining focused cases or full matrix ran. The image passed `xtask verify`, but that does not establish boot parity.

The PNP/root-window mismatch remains open. Empty-input IOAPIC controls and a fresh payload/matrix are still required after the source repairs.
