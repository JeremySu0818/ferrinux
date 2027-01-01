# HPET snapshot Q35 matrix — 2027-01-01

Job `a4c3a396798b` exited 0 with **20/20 DIFF-PASS** and no retries. All eight
raw boots contain `Run /init` and `FERRINUX-INIT: done, requesting orderly
shutdown`; none contains `FERRINUX-MB5A: PANIC` or `FERRINUX-PANIC-MODEL`.
The previously failing 512 MiB flag leg now completes normally.

All eight metadata files identify image
`4e34b2d9e60da709fddad2b4463bd6de462bb99c75417db31c76ad1e1f6d2ff5`, matching
`payload-build-record-hpet.json` and the current image. The 13 staged Rust
blob IDs match `workspace-hpet-retry.log.gz`, with no unstaged Rust changes.
The job used live snapshot HEAD `cd48cc4d2e4afeb06a38b47ddb8ba4d0a0d0aa4d`
and pinned Linux `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The matrix, all comparison reports, attempts, raw logs, metadata, and job
receipt are preserved here. This is a bounded boot-matrix pass, not full
Ferrinux acceptance: NPROC geometry, real SMP/RCU/scheduler behavior, the E820
resource array/tree, and the other open obligations remain separate.
