# Failed full matrix for the first SLUB geometry image

- Job: `35aa61bb4f17`; launcher state `failed`, exit `1`. The raw job log
  records `MATRIX slub-geometry-error-path-20270102 pass=16 fail=4 (of 20)`.
- Tested image: `/tmp/opencode/slub-geometry-image-a2f6bca1.bin`, SHA-256
  `a2f6bca193d05a04b864388bcfed906a4e9fd7644d171c57492d134de7ae606b`.
  `dist/ferrinux-mb1-x86_64.bin` has the same hash. The uncompressed payload
  SHA-256 is `69710ecf6e89c38d34dd7e5882db8abc8aa24c4ef991d7635cee33835a3fb924`.
- Source identity: HEAD `2d870ff8fede321dbd9b248115a3460e5b64aa60`; four
  incremental Rust entries, raw snapshot SHA-256
  `88b77c1ca23d477e5cdf5158cdd876c3c7cbb128d0208adcec58735337722630`.
  `source-index.txt` matches the current staged index and there are no
  unstaged Rust/tool/test changes.
- Sixteen comparisons are `DIFF-PASS`. The four failures are all `flag512`
  checks: `check_meminfo`, `check_zonemap`, `check_rcu_window`, and
  `check_cmdline_logbuf` are `DIFF-FAIL` because the replacement has no
  command-line echo, RAMDISK/Memory/E820 records, zonemap output, or RCU
  window. This is a truncated boot, not a demonstrated producer mismatch.
- `flag512` had one attempt and ended `final=no-completion-sentinel`. Its
  metadata records QEMU `124` after 180 seconds. The raw serial log contains
  only SeaBIOS/iPXE output and ends with the QEMU timeout; it has no Linux
  banner, command line, completion sentinel, or model panic. Its SHA-256 is
  `45dcf0758d545f7063443e738f6b59eb34a15ded006754468111ade50940ee37`; the
  metadata SHA-256 is `f4c6d84247e76f6e981dda51bdb9d28d77f26fbda7cfba89fa11a19a7e2651df`.
- The other seven boots (`reg256`, `flag256`, `reg512`, `reg2048`,
  `flag2048`, `reg4096`, and `flag4096`) each reached the model on attempt 1
  with QEMU `99` and the completion sentinel. Their raw logs and metadata
  were hash-checked against the original runner files.

The next diagnostic is a focused regular 512 MiB `ferrinux.meminfo` reproduction
on this same immutable image. Do not tune reservation geometry or synthesize
NPROC values. The consumer-level panic-message correction remains a separate
required follow-up before any final commit.
