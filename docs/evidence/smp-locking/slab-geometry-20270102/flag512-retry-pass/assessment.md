# Passed focused `flag512` reproduction

- Job: `83500aac4fe3`; launcher state `passed`, exit `0`, runner verdict
  `RAN-TO-END (isa-debug-exit)`, and metadata QEMU exit `99`.
- Tested image: `/tmp/opencode/slub-geometry-image-a2f6bca1.bin`, SHA-256
  `a2f6bca193d05a04b864388bcfed906a4e9fd7644d171c57492d134de7ae606b`;
  `dist/ferrinux-mb1-x86_64.bin` has the same hash. The uncompressed payload
  SHA-256 is `69710ecf6e89c38d34dd7e5882db8abc8aa24c4ef991d7635cee33835a3fb924`.
- Source identity: HEAD `2d870ff8fede321dbd9b248115a3460e5b64aa60`; four
  incremental Rust entries, snapshot SHA-256
  `88b77c1ca23d477e5cdf5158cdd876c3c7cbb128d0208adcec58735337722630`.
  `source-index.txt` matches the current staged index and there are no
  unstaged Rust/tool/test changes.
- Conditions: q35/`qemu64`, 512 MiB, four CPUs, and
  `console=ttyS0 panic=-1 ferrinux.meminfo` with the shared pinned initramfs.
- `flag512.log` contains the Linux banner, command line, E820/memory output,
  and exactly one `FERRINUX-INIT: done, requesting orderly shutdown` sentinel
  at line 390. It has no `FERRINUX-PANIC-MODEL` line. `flag512.meta` records
  QEMU `99`; its SHA-256 is
  `713a3ae4f978d572edfa401bbf416a742c3cf96ba5d4eee8a96557110da9be6e`.
  The raw log SHA-256 is
  `235344477af171a6e4ff6a2a18786e5079364aaba11b817f60809e2dcd591132`.
- `cmp-meminfo.txt`, `cmp-zonemap.txt`, `cmp-rcu-window.txt`, and
  `cmp-cmdline-logbuf.txt` are all `DIFF-PASS` with zero hard-check failures.

This establishes that the earlier `flag512` timeout was not a deterministic
producer mismatch. It does not close the full matrix gate. The consumer-level
panic-message correction and a fresh full matrix on the corrected image remain
required before commit.
