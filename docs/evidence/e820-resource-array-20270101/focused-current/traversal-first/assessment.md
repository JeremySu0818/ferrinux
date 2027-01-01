# Failed first traversal-fix payload boot job 5d776c1e9ba2

- Job state: `failed`; launcher exit `3` (harness timeout), QEMU exit `124`
  after 180 seconds. This is not a passing boot gate.
- Tested image: `dist/ferrinux-mb1-x86_64.bin`, SHA-256
  `031165619f0f86f2f8891f3eaeadad18bc30dbda1b1f56e05242efc96dc39bab`.
  The build record and current file match. The uncompressed payload hash
  `996ca7a5856beb75e3cfd706ec2f348cc4d6821432d61a00fa783d6e2b116201`
  also matches `build/payload.bin`.
- Conditions: q35, `qemu64`, 4096 MiB, 4 CPUs, regular command line
  `console=ttyS0 panic=-1`, with the shared pinned initramfs.
- Source identity at inspection: HEAD `672c58d8e406dd95c5234831537cada3e89f4307`;
  36 staged Rust/tool/test entries in `source-index.txt`, SHA-256
  `51aa5dd5c5082991b6e5823e8e8ff441e8f03d8ce2afe40b0a0b1c651154754d`;
  no unstaged changes under `rust`, `tools`, or `tests`.
- Raw serial evidence: `reg4096.log` (SHA-256
  `8b5312e798608c9aaa6766849960df1e0a3884e5bbcb0ff1a482be7495fd215d`).
  Line 198 is `FERRINUX-PANIC-MODEL: pci-enumeration window out of model`;
  the required `FERRINUX-INIT: done, requesting orderly shutdown` marker is
  absent. `reg4096.meta` records QEMU `124` and the 180-second timeout.
- The first census implementation was subsequently found to invert
  `next_resource`'s `skip_children` argument in multi-level trees. This image,
  its workspace receipts, and this boot are record-only, not closure evidence.
  The isolated before/after probes are in `traversal-deep-probe/`.

The failed job was inspected before acknowledgement. Apply the validated
`matches` correction and the discriminating multi-level host regression, then
rerun all affected workspace and payload gates on a new snapshot.
