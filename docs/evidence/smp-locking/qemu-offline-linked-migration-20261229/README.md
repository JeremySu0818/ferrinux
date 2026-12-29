# Linked migration and kernel barrier payload/QEMU verification — 2026-12-29

Candidate base HEAD: `b440b58ec0876f5cc7136e5040b19fcd9f90841e`
Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

## Commands

```sh
cargo run --locked -p xtask -- build \
  --milestone offline-linked-migration-20261229 \
  --record build-record-offline-linked-migration-20261229.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64" \
  bash tools/tests/run_matrix.sh offline-linked-migration-20261229
```

## Results

- Payload build and `xtask verify` passed.
- Image SHA-256: `ceb26a1d42c47192754faa603024bcbd9ddb0b61e2ed5da1473395c19ade9d2c`.
- Build-record SHA-256: `327b751130f28c7612f6430a5664e06946ef71be9ed9279a31028b0bc4bfbe48`.
- QEMU matrix: **20/20 DIFF-PASS**. All eight boots reached the model on the
  first attempt; no PIT retry was needed.
- Four regular-boot `conditions equivalence` metadata checks remain skipped;
  they are not Miri ignored tests. All comparison verdicts are DIFF-PASS.
- `matrix-raw.tar.gz` contains attempts, comparisons, and boot logs;
  `payload-hashes.txt` records the image and build-record hashes.

This verifies the candidate payload and boot matrix. It does not establish the
full blocking kernel `rcu_barrier` driver, dead-CPU transition, live hotplug,
or the full SLUB SMP Miri gate.
