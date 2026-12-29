# Per-CPU RCU queue payload/QEMU verification — 2026-12-29

Base HEAD: `3644c889e1dc9783e0ab81785524b0deb1181c72`

Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

## Commands

```sh
cargo run --locked -p xtask -- build \
  --milestone percpu-rcu-queue-20261229 \
  --record build-record-percpu-rcu-queue-20261229.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64" \
  bash tools/tests/run_matrix.sh percpu-rcu-queue-20261229
```

## Results

- Payload build and `xtask verify` passed.
- Image SHA-256: `825e360c8a78dbcbce4e1f962ad1ec590d593c19f4bd6dbaa5e949c04366fc39`.
- QEMU matrix: **20/20 DIFF-PASS**, eight first-attempt boots, no retries.
- Four regular-boot `conditions equivalence` metadata checks remain skipped;
  they are not Miri ignored tests. All comparison verdicts are DIFF-PASS.
- `matrix-raw.tar.gz` contains attempts, comparisons, and boot logs;
  `payload-hashes.txt` records the image and build-record hashes.

This verifies the per-CPU queue changes through the payload and boot matrix.
Offline queue migration, kernel `rcu_barrier_entrain`, live hotplug, and the
full SLUB SMP Miri gate remain open.
