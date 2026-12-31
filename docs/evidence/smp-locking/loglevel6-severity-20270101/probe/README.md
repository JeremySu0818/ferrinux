# Loglevel severity differential

Candidate image: `1732264b672e580f9d79b3fc29366aa2baa4ed0653b22112f6fd81270f9d5264`.
The same initramfs and Q35 command were used for the reference and candidate.

The severity repair changes 20 existing record producers from level-6 `record`
to the upstream `KERN_NOTICE` or `KERN_WARNING` level. It does not add a new
announcement model or alter calibration/audit behavior.

- `loglevel=6`: all mapped notice/warning records now appear in the candidate
  in the same order as the reference. The normalized diff retains only the
  expected per-build banner metadata, timing-dependent calibration drops, and
  the deferred `audit: type=2000` record. Calibration differences require the
  structural permitted-outcome review; the deferred audit record keeps the full
  comparison **DIFF-FAIL**, not a parity claim.
- `loglevel=5`: the timestamp-normalized diff is empty (zero lines).
- Default loglevel: the comparison still contains the pre-existing geometry,
  timing, ordering, audit, and termination differences. Comparing the old and
  new candidate outputs shows no new severity-related output change.

`differential.json` records the exact image, input hashes, remaining differences,
and limits. Raw reference/candidate logs, metadata, control logs, and unfiltered
diffs are retained here. Calibration estimates and the audit record were not
synthesized to make the comparison pass. Reproduce the normalized diff with
`python3 compare.py REFERENCE.log CANDIDATE.log`; the helper removes only
timestamp fields, not memory-map brackets or message content. The boots use
`tools/qemu/run_kernel.sh` with the pinned Q35 geometry and initramfs, appending
`console=ttyS0 panic=-1 loglevel=6`, `console=ttyS0 panic=-1 loglevel=5`, or
`console=ttyS0 panic=-1` for the default control.
