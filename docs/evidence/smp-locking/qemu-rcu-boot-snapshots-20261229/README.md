# RCU snapshot payload/QEMU verification — 2026-12-29

Base HEAD: `1e8648d6f1cc73b64214a6d9f271c3ed6ff4fe39`

Linux pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`

## Commands

```sh
cargo run --locked -p xtask -- build \
  --milestone rcu-boot-snapshots-20261229 \
  --record build-record-rcu-boot-snapshots-20261229.json
cargo run --locked -p xtask -- verify dist/ferrinux-mb1-x86_64.bin
FERRINUX_QEMU="$PWD/../ferrinux-ref/qemu-11.1.4/usr/bin/qemu-system-x86_64" \
  bash tools/tests/run_matrix.sh rcu-boot-snapshots-20261229
```

## Results

- Payload build and `xtask verify` passed.
- Image SHA-256: `f54a8d636351916004052772bf36006d572ae521e29c72b6491da7bb557db054`.
- QEMU matrix: **20/20 DIFF-PASS**, eight first-attempt boots, no retries.
- Four regular-boot `conditions equivalence` metadata checks remain skipped;
  they are not Miri ignored tests. All comparison verdicts are DIFF-PASS.
- `matrix-raw.tar.gz` contains attempts, comparison outputs, and boot logs;
  `payload-hashes.txt` records the image and build-record hashes.

This verifies the RCU snapshot changes through the payload and boot matrix. It
does not close offline callback migration, barrier entrainment, live hotplug,
or the full SLUB SMP Miri gate.
