# Focused RCU boot-concurrency Miri result

Job `f8fdc76dbca0` ran at Ferrinux HEAD
`cba2d3d36d051a0873cc51e3726a92d9cb06a4ef` with the pinned Linux reference
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` and a live, clean source tree.

Command:

```sh
FERRINUX_MIRI_RESERVE_MIB=2048 FERRINUX_MIRI_WORKER_MIB=4096 \
python3 tools/tests/run_miri.py -p rcu -t boot_concurrency --jobs 1 \
  --log-dir /tmp/opencode/miri-boot-concurrency-20261229-cba2d3d3
```

The smaller host budget is specific to this one-target run; it is not a
reduction of the full SLUB SMP admission gate. The runner's default budget is
for the large sheaf target. One worker was used. The host list contained exactly
`concurrent_online_initialization_is_serialized`; the Miri execution reported
the same test once and passed 1/1 with zero failed and zero ignored tests.
`results.json`, `summary.txt`, the compressed build/list/execution logs, and
`job.json` preserve the inputs and raw evidence.

This verifies only the focused RCU boot-concurrency regression. General RCU
concurrency, full RCU initialization, real scheduler/IRQ/migration/hotplug,
the full SLUB SMP Miri group, and live page-table/`VM_ACCOUNT` verification
remain open. The job was acknowledged only after these records were preserved.
