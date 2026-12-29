# Focused SLUB SMP Miri result

Job `ada6eea02f6a` ran at Ferrinux HEAD
`2bba07acc0415bd3625e7c19873644fe305e13da` with the pinned Linux reference
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` and a live, clean source tree.

Command:

```sh
FERRINUX_MIRI_RESERVE_MIB=2048 FERRINUX_MIRI_WORKER_MIB=4096 \
python3 tools/tests/run_miri.py -p slub \
  -t smp_ownership_tests -t smp_context_tests \
  -t smp_partial_collection -t smp_sheaf_retry --jobs 1 \
  --log-dir /tmp/opencode/miri-slub-focused-20261229-2bba07ac
```

The one-worker, small-target host budget does not reduce the full SLUB SMP
admission gate. The host lists and Miri executions matched exactly:

- `smp_ownership_tests`: 4 passed, 0 failed, 0 ignored.
- `smp_context_tests`: 1 passed, 0 failed, 0 ignored.
- `smp_partial_collection`: 3 passed, 0 failed, 0 ignored.
- `smp_sheaf_retry`: 1 passed, 0 failed, 0 ignored.

Total: 9 passed, 0 failed, 0 ignored, 9 expected. `results.json`, `summary.txt`,
compressed build/list/execution logs, and `job.json` preserve the evidence.
The execution logs also contain the existing integer-to-pointer provenance
warnings in the sparse/page-allocation fixtures. Those warnings limit the
strong provenance claim; this is not a full soundness or SMP closure result.
General RCU concurrency, full initialization, real scheduler/IRQ/migration/
hotplug, the full SLUB SMP Miri group, and live page-table/`VM_ACCOUNT`
verification remain open. The job was acknowledged only after preservation.
