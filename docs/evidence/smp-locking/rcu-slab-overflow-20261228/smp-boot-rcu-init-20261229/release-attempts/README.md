# Boot-guard release attempts

`snapshot-missing-input.log.gz` and `snapshot-missing-input-job.json` preserve
job `a3dc937a3029` (exit 101). Its `--rust-snapshot` export omitted
`docs/evidence/vfs-range/reference.txt`, required by `fs/core/tests/read_write.rs`
at compile time. This is an input-export failure, not a Rust test failure and
not evidence against the boot-guard change. The failed job was acknowledged
only after these records were preserved.

The retry job `3d1f41834c8c` ran the same staged Rust changes live, where the
required evidence file exists. `live-release.log.gz` and
`live-release-job.json` record its pass: 2,045 tests in 356 result blocks,
zero failures and zero ignored tests. The four warnings are pre-existing
unrelated I²C/memblock diagnostics. The job was acknowledged after inspection.
General SMP and registry closure remain open.
