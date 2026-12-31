# RAR0 route writer

This directory preserves the RAR0 route-writer candidate on image
`496817026e1f4330869815cd207aeb3b68e1042006b896f50a04ab404f144d30`.

- Build job `68016b8cb383`: exit 0; `xtask verify` and the byte-exact image
  round-trip pass. See `build.log` and `build-record.json`.
- Workspace job `60bff07f4116`: **2,468 passed**, zero failed or ignored, exit
  0; the original log matches the staged Rust inputs.
- Reference probe job `870850365bac` and Rust probe job `70bd85c1b5f2` produced
  a **13-line normalized DIFF-PASS** for the valid MAC transition. Both QEMU
  monitors independently read `RAL=0x00000002` and `RAH=0x80004200` at physical
  address `0xfeb85400`; see `reference-monitor.txt` and `rust-monitor.txt`.
- Standard Q35 matrix job `d18dc867dc73`: **20/20 DIFF-PASS**, with all eight
  boots on attempt 1 and no retries.

The route writer validates first, writes RAR0 through the existing BAR0
`ProbeIo` adapter, reads the address back, and publishes the registry only after
a matching readback. Writer errors and mismatches preserve the previous registry
address. The differential covers one valid MAC transition and its monitor
readback; it does not establish route-cache/TX reset, other RAR entries, or
general hardware parity. See `docs/inventory/obligations/deferred-net-ratelimit.md`.
