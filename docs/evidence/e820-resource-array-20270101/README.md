# E820 resource-array evidence

This directory preserves historical failed and passing runs for different
source snapshots. A result for one image does not verify another image.

- `matrix/` and `job-d4588e7521ab.log` preserve the failed diagnostic-i run.
  Its raw 4096 MiB logs ended at the PCI-enumeration model panic, and its
  regular 4096 MiB comparison only covered the protocol subset. The failed
  evidence remains record-only.
- `matrix-level6-census-failed/` preserves matrix `acd452d017f2` (19/20; only
  `reg512` lacked a completion sentinel). `matrix-level6-census-retry/`
  preserves the later 20/20 rerun `80c83489dcc9` on image `1e3cf2d5…`.
  Both are historical after the late-attachment guard edit.
- `late-guard-source-index.txt`, `workspace-ad-late-guard-debug.log.gz`,
  `workspace-ad-late-guard-release.log`, and the corresponding job receipts
  preserve the later debug/release workspace gates. See
  `workspace-verification.md` for their counts and the payload/matrix status.
- `payload-level6-census-verification.md` records the earlier image's
  format/round-trip and boot evidence; it is not a live-parity claim for the
  later snapshot.
