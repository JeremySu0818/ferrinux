# Assessment — SLUB creation-error consumer boundary

## Scope and pinned contract

The changed production path is `kmem_cache_create` in
`rust/mm/slub/src/create.rs`, with the shared errno mapper in
`rust/mm/slub/src/init_chain.rs`. The pinned consumer is
`__kmem_cache_create_args` at `mm/slab_common.c:318-408`; the lower-level
creation and release paths are `create_cache` at `:232-264` and
`do_kmem_cache_create` at `mm/slub.c:8815-8911`.

The upstream boundary owns the final error transition after `create_cache`
returns an error, releases the duplicated name, unlocks the slab mutex, and
then either panics under `SLAB_PANIC` or emits the warning/stack path. The Rust
repair keeps the lower-level rollback transaction ahead of the consumer panic
and uses the same negative errno in the panic text. It does not alter merge
lookup, flag validation order, descriptor ownership, or registry IDs.

## Distinguishing cases and observations

| Public-caller case | Pinned result | Observation before repair | Observation after repair |
|---|---|---|---|
| Invalid flag bit with `SLAB_PANIC` | consumer panic, `-EINVAL` | lower-level `kmem_cache_create` panic text | exact consumer panic, `-22`; registry unchanged |
| Invalid free-pointer offset | consumer panic, `-EINVAL` | lower-level `create_cache` panic text | exact consumer panic, `-22`; no descriptor allocated |
| Descriptor allocation exhausted | consumer panic, `-ENOMEM` | returned `ZallocOom` | exact consumer panic, `-12`; registry unchanged |
| Node initialization exhausted | consumer panic, `-EINVAL` | returned `NodeInitFailed` | exact consumer panic, `-22`; rolled-back registry unchanged |
| Sheaf initialization exhausted | consumer panic, `-ENOMEM` | returned `SheafBootstrapFailed` | exact consumer panic, `-12`; rolled-back registry/barn unchanged |
| Per-CPU backend returns no area | consumer panic, `-ENOMEM` | covered by the shared mapping | exact consumer panic, `-12`; rolled-back registry unchanged |

The initial five-case red run is preserved in `before-consumer-boundary.log`;
it failed all five cases with the observations above. The initial fixed run is
in `after-consumer-boundary.log`. The complete debug/release logs include the
additional per-CPU case and the pre-existing geometry panic regression.

## Verification

- Focused public-caller regressions: 6/6 pass in the complete target.
- Complete SLUB debug: 33 targets, 433 passed, 0 failed, 0 ignored
  (`slub-complete-debug.log`).
- Complete SLUB release: 33 targets, 433 passed, 0 failed, 0 ignored
  (`slub-complete-release.log`).
- Both runs explicitly include `src/lib.rs`; the integration-only logs are
  retained but are not used as complete-suite evidence.
- `cargo fmt --check -p slub`: pass (`fmt.log`).
- `cargo clippy --locked -p slub --all-targets`: pass (`clippy.log`).
- Debug and release doc-tests: pass with zero tests (`doc-debug.log`,
  `doc-release.log`).
- Workspace debug job `102028d79919`: exit 0; raw `workspace-debug.log.gz`
  has 442 result lines, 2765 passed, 0 failed, 0 ignored, `Exit 0`, all six new
  regressions, and an embedded staged-input snapshot matching the current
  index. The job receipt and log are preserved as `job-102028d79919.*`.
- Workspace release job `392f08c60da2`: exit 0 with the same 442 result lines,
  2765 passed, 0 failed, 0 ignored, `Exit 0`, all seven relevant regressions,
  and a matching staged-input snapshot. Its receipt and log are preserved as
  `job-392f08c60da2.*`.
- `audit-pre-payload.log`: debug/release SLUB and workspace target multisets
  and timing-normalized result sequences match; all counts and new regressions
  are present. Timing fields were normalized only in this audit, never in the
  raw logs.
- Payload build job `04394a954021`: exit 0. `build.log` and
  `dist/build-record-slab-create-panic-20270102.json` record image SHA256
  `ba275871d345bef69e2b9dc9a561453ed0d5fd8100df1e44d5b55ccffb8fb711`; payload,
  setup, stub, and gzip component hashes match the record.
- Payload verification job `f612f1402b14`: exit 0 (`verify.log`). The preserved
  image `/tmp/opencode/slab-create-panic-image.bin` has the same SHA256, and no
  Rust/tool/test inputs changed during build or verification.

- Full matrix retry job `88aa06cad3aa`: exit 0 with 20/20 `DIFF-PASS` comparisons
  and complete raw logs (391–399 lines, all late-boot markers, one completion
  marker per boot). `matrix-final/` and `matrix-final-audit.log` preserve the
  independent byte-identical replay, QEMU paths, image hash, and matching source
  snapshots. The earlier `0e7ca65e4ff2` capture is retained as rejected in
  `matrix-rejected.md` and `matrix-truncated/`; the focused `614f0f322db8`
  reproduction in `reg512-repro/` is also preserved.

No result from another image or an earlier source snapshot is used as closure
for this candidate. The broader SMP/RCU/scheduler, NPROC, registry, legacy IO,
and other subsystem obligations remain open.

## Remaining boundaries

The registry fixed-capacity and destruction work, unsupported per-CPU
new-chunk/population paths, non-`SLAB_PANIC` warning/stack behavior, real SMP
and RCU behavior, NPROC reservation geometry, and the rest of the rewrite stay
open. Model-only errors are deliberately not assigned synthetic Linux errnos.
