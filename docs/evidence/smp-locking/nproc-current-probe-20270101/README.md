# Fresh NPROC probe on the register-dump image

The earlier temporary `/tmp/opencode/nproc-probe-initramfs.cpio.gz` was absent,
so the preserved `nproc-order-final-20261231/probe.rs` was rebuilt with the
pinned `x86_64-unknown-none` Rust toolchain and packed into a new archive. Both
reference and candidate used that identical archive
(`d4afddfef09b712dee1de5b8502c847d850609326bb13ae94facf4c1bedb5e61`).

On candidate image `9560c02c48843d4dd8d14dfa9a697cfefde10358fea0a7d82c3671bbbe0a717b`,
the fresh results are:

- reference: `RC=0`, `CUR=MAX=7881`, `BADRC=-22`, `NULLRC=-14`;
- candidate: `RC=0`, `CUR=MAX=8029`, `BADRC=-22`, `NULLRC=-14`.

Both guests reached their orderly shutdown. The result is **DIFF-FAIL for the
initial NPROC geometry**, not a mutation-logic failure. Raw logs and metadata
are retained in `reference-qemu/` and `candidate-qemu/`; the exact values and
input hashes are in `differential.json`.
