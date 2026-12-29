# Inline offline migration payload/QEMU verification — 2026-12-29

Base HEAD: `a8e9d0df1b53bc8137e444ddd082b618178b6176`

Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

## Commands

```sh
cargo run --locked -p xtask -- build \
  --milestone offline-inline-migration-20261229 \
  --record build-record-offline-inline-migration-20261229.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64" \
  bash tools/tests/run_matrix.sh offline-inline-migration-20261229
```

## Results

- Payload build and `xtask verify` passed.
- Image SHA-256: `ec79407dd5a820412c1074dc0bfb7eddaac3cc6aeffc765b9fd7f672125f1ddf`.
- QEMU matrix: **20/20 DIFF-PASS**. Seven boots passed on the first attempt;
  `flag2048` passed on attempt 2 using the harness's bounded PIT retry.
- Four regular-boot `conditions equivalence` metadata checks remain skipped;
  they are not Miri ignored tests. All comparison verdicts are DIFF-PASS.
- `matrix-raw.tar.gz` contains attempts, comparisons, and boot logs;
  `payload-hashes.txt` records the image and build-record hashes.

This verifies the inline migration changes through the payload and boot matrix.
Linked continuation migration, kernel `rcu_barrier_entrain`, live hotplug, and
the full SLUB SMP Miri gate remain open.
