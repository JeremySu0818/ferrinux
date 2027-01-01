# Live first-chunk producer capture — 2027-01-01

These are intentional failed diagnostic captures, not passing boot or NPROC
suites. Both jobs stopped at the payload's `fork_init` memblock snapshot through
GDB and killed the disposable guest.

- Job `18d880bbbb07`: exit 4; runner verdict `AMBIGUOUS`; raw QEMU log ends with
  `QEMU: Terminated via GDBstub` and has no `NPROC:done` completion marker.
- Job `10d263c6b165`: exit 4; the same intentional termination. Its complete
  GDB console output is retained in `gdb-full.log`.

## Tested inputs

- Live source HEAD for the early diagnostics: `08769cd4da6149ab7f37196af8b2e98f7ee8a5cc`.
  Their exact patch/source snapshot is preserved in `tested-inputs-initial.patch`,
  `tested-inputs-initial.sha256`, and `source-initial/`. The final candidate's
  corresponding files are `tested-inputs.patch`, `tested-inputs.sha256`, and
  `source/`; later hint-repair captures use the final candidate, not the initial
  snapshot.
- Initial image: `dd67cba51c140785341796b473e67cbaa600180b535f8e345a5027d497c60a1f`;
  its build record is `build-record.json`. The hint-repair and final build records
  are `build-record-hints.json` and repo-relative `dist/build-record-percpu-first-chunk-final-20270101.json`.
- Initramfs for all probes: `d4afddfef09b712dee1de5b8502c847d850609326bb13ae94facf4c1bedb5e61`.
- Q35, 2048 MiB, four CPUs, `console=ttyS0 panic=-1 nokaslr`; exact commands are
  in the `job-*.log` records and QEMU metadata files.
- `tested-inputs-initial.sha256` and `tested-inputs.sha256` record the respective
  image, initramfs, and changed Rust inputs.

## Observed producer effects

The capture at the snapshot reports `RUST_NR_PAGES=0x7d734`, `RCNT=27`, and
`RSV_TOTAL=0x294aefa` (the earlier capture was `0x7d759`, 17 regions, and
`0x2925fea`). New reserved extents include the configuration tables, reserved
and dynamic chunk objects/maps, metadata blocks, and the 336-byte chunk-slot
list. The per-CPU template section remains 144 bytes; this capture does not
close the reference's 176,920-byte section or the NPROC differential.

The raw reservation list, full per-CPU state dump, GDB script, runner logs,
and QEMU metadata are preserved beside this README. Acknowledgement of the two
jobs means their intentional failed captures were inspected and retained; it
does not mark either job as passed.

## Pinned-reference differential

Job `2194a2db3936` is the corresponding intentional reference capture. Its
exit is also 4 with `AMBIGUOUS` and `Terminated via GDBstub`; the reference
image hash is `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`,
and the reference checkout remains at `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
The raw reference log, metadata, GDB script, and GDB output are retained here.

The reference chunk fields decode to the pinned initial geometry (three
reserved pages and eight dynamic pages), while the snapshot also contains
later dynamic per-CPU activity: the reference dynamic chunk has `free_bytes`
`0x6f74`, `nr_empty_pop_pages` 6, and the global populated count is 53 pages.
The Rust capture has the initial dynamic empty count 7 and populated count 10
pages because its static section is still 144 bytes and no later dynamic
allocation consumer has been implemented. This is an open producer/consumer
gap, not a license to inject an allocation or tune the NPROC result.

Job `9b0f3b901600` is retained as an invalid diagnostic, not a passing
initial-state test. Its runner reached orderly shutdown because the GDB
breakpoint was miscomputed by `0x1000`; the raw GDB log contains only
`[Inferior 1 (process 1) exited normally]` and no chunk capture. The corrected
return address is `0xffffffff83608295`.

Job `fb7dd5259318` is the corrected Rust capture on image
`89a6dc2b356f13aa670131c63e3d6358123227e7bfa4da2963b7e9ce5dee2159`.
Its intentional exit is 4 with `AMBIGUOUS` and `Terminated via GDBstub`.
After replacing the full recomputation with the pinned incremental hint
updates, the decoded Rust fields have the same hint pattern as the initial
reference: dynamic `left_free` is `0x2000`, reserved `left_free` is `0xc00`,
and the stale `right_free` values follow the respective start offsets. The
remaining static-size and later dynamic-consumer differences stay open.

Jobs `d0f522d330bf` (reference) and `43e43e199637` (Rust) additionally retain
the initial per-block metadata dumps.  The first block's free-run hints, the
full blocks' `0x400` hints, and the reserved suffix block's left/free fields
match the pinned incremental pattern after accounting for the different
start offsets.  These are intentional failed GDB captures, not passing NPROC
or full per-CPU allocator tests.

The first final matrix attempt `f7d93d07f2c0` passed 19/20 checks; `reg512`
timed out before kernel output and is retained in `matrix-final/`. The unchanged
image then passed focused reproduction `1052070f0c0a` with the init completion
marker, preserved in `reg512-repro/`. Subsequent full-matrix attempts are
retained below; none is counted as a pass unless its comparisons pass.

The fresh matrix `0ffb2a0d4b05` passed 18/20: `reg512` completed, but `flag512`
had a truncated serial stream after `..TIMER`, causing the `check_meminfo` and
`check_rcu_window` failures. Its raw attempt is retained in `matrix-final2/`.
Focused reproduction `6f8dcf54d52a` is running with the same image and command;
no serial-flush repair is claimed from the truncation alone.

Focused reproduction `6f8dcf54d52a` then timed out before kernel output and is
retained in `flag512-repro-failed/`. A subsequent GDB-tagged boot `efbcc34d6d61`
completed normally with all 391 lines and the init marker in `flag512-gdb/`;
its GDB script failed before capture (`gdb-invalid.log`), so that job is not an
instruction-level diagnosis. The intermittent early/serial failures remain
unresolved pending a clean full-matrix result.

Matrix `3380d1662c8a` passed 18/20: `flag4096` had the same post-`..TIMER`
truncation pattern and is retained in `matrix-final3/`. The combined
`run_init` diagnostic `2b8e71c1fd4b` then completed all 390 lines, including
`Memory:`, `Run /init`, and the init marker, with `REAL_ACTIVE=1` and
`CON_SEQ=0x17b`; its ring dump and final log are in `flag512-runinit2/`. Final
matrix `22abcdb33f1b` passed 20/20 with every boot on attempt 1; its raw logs
and comparisons are in `matrix-final4/`. The earlier failed attempts remain
preserved and are not counted as passes.

## Nosave allocation-failure witness

The second non-adjacent nosave allocation was forced to fail by setting only
its `current_limit` to zero in a disposable Q35 guest. The post-record ring in
`nosave-ring-post/` contains `register_nosave_region: Failed to allocate
0x0000000000000020 bytes`. GDB shows the node count, reserved count/total, and
list tail unchanged by the failed allocation. The raw QEMU log is empty because
this failure precedes console activation; the ring dump is the authoritative
message witness. The earlier state-only capture is in `nosave-fail/`.
