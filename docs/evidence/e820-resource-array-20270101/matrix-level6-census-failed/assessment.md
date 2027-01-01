# Failed full matrix for the level-6 census image

- Job state: `failed`; launcher exit `1`. The harness reports
  `MATRIX e820-resource-array-level6-census-20270101 pass=19 fail=1 (of 20)`.
- Tested image: `/tmp/opencode/root-window-decoder-image-1e3cf2d5.bin`, SHA-256
  `1e3cf2d58b63520149276275deeb8b17821c49afff4368b5eaf0280fa43c3f29`;
  `dist/ferrinux-mb1-x86_64.bin` has the same hash. The uncompressed payload
  hash is `73f1e8c3a04aea5afcb5af8e1859a1009beb89a07b10c65992130d3b331367a0`.
- Source identity: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`; 38 staged
  Rust/tool/test entries, raw snapshot SHA-256
  `170ec141baf71d364a0e4ea604521f875b0d21f6a9f1e935ab8c28e354878b15`.
  The current staged source index is byte-identical and there are no unstaged
  changes under `rust`, `tools`, or `tests`.
- All 19 other comparison files are `DIFF-PASS`. The sole failure is
  `cmp-reg-512.txt`: `REG-CMP 512 rc=1`, with `VERDICT: DIFF-FAIL` because the
  replacement has no command-line line, no E820 entries, and no gap sequence.
- `reg512` had one attempt and ended `final=no-completion-sentinel`. Its
  metadata records QEMU `124` after 180 seconds, q35/`qemu64`, 512 MiB, 4 CPUs,
  and the regular `console=ttyS0 panic=-1` command line. The original raw log
  (`/home/jeremy/ferrinux-ref/qemu-logs/mxb-e820-resource-array-level6-census-20270101-reg512-20270101T163402Z.log`,
  SHA-256 `1f5e545337d0c879c28a908d7c3355481002eb43ca2b53fd24ee75da169021b1`)
  contains only eight SeaBIOS/iPXE lines and ends with the QEMU timeout; there
  is no kernel output or `FERRINUX-INIT` completion marker. Its metadata
  SHA-256 is `52a352c1069bcee56c5480c227e77b7b7cfd8555c47c2e78054e1b31a242c4ae`.
- Every other attempt reached the model: `reg256`, `flag256`, `flag512`,
  `reg2048`, `flag2048`, `reg4096`, and `flag4096` all succeeded on attempt 1.
  The failed 512 MiB regular boot is therefore isolated, not a matrix-wide
  producer failure.

The next diagnostic is a focused regular 512 MiB reproduction on this same
immutable image. Preserve the result and do not tune reservation geometry or
synthesize NPROC values. A transient early-boot failure and a deterministic
producer mismatch must be distinguished before changing source.
