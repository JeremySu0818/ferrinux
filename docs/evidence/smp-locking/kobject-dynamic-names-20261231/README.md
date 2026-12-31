# Dynamic kernfs link names

This directory preserves the dynamic sysfs link-name candidate on image
`55bef9e26ae5d784f178fbf374f56015e24693df18f1429dd1a0f2b43b7af767`.

- Build job `03ffb2a5c4aa`: exit 0; `xtask verify` and the byte-exact image
  round-trip pass. See `build.log` and `build-record.json`.
- Workspace job `ca51111c9f04`: **2,463 passed**, zero failed or ignored, exit
  0; the original log matches the staged Rust inputs.
- Standard Q35 matrix job `6030086d8d00`: **20/20 DIFF-PASS**, with all eight
  boots on attempt 1 and no retries. Raw logs and comparisons are under
  `matrix/`.
- Focused host regressions cover 300-byte names, duplicate detection,
  removal/reuse, C-string truncation, and failure of either allocation stage.

The implementation stores long link names in fallible dynamic side storage and
observes them through a table-backed `LinkView`. Existing CPU/node and
memory/node callers use fixed short-name buffers, so this is **not** a live
long-name differential. General sysfs/VFS, arbitrary-length kobject/kernfs node
names, a real long-name producer, and the separate kernfs target-lifetime
contract remain open. See `docs/inventory/obligations/live-kobject-links.md`.
