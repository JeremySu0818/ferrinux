# mremap source-cleanup differential — 2026-12-29

## Scope and distinguishing case

Base: `7ab4d69cebe776be421943fc8d77b83bc753e4cb`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The fixture is a locked source VMA `[0x1000, 0x5000)` and an equal-length
`MREMAP_FIXED | MREMAP_MAYMOVE` request moving `[0x3000, 0x4000)` to
`0x9000`. The first and second `vm_area_dup` allocations during source
cleanup are failed in turn. Pinned `move_vma` (`mm/mremap.c:1394-1446`)
commits the destination and its accounting, calls the void, best-effort
`unmap_source_vma` (`:1176-1271`), and returns the destination even when
cleanup fails. The previous Rust caller propagated `do_munmap` and returned
`-ENOMEM` instead.

## Pinned probe

A disposable copy of `tools/oracle/vma` archived the pinned sources and ran
the upstream 26 test bodies before adding the probe. Scratch-only
harness adaptations supplied the missing userspace `hiwater_vm` field and
no-op KSM/userfaultfd stubs. The userspace `move_page_tables` stub reported
one page so the probe could reach the VMA cleanup; it does **not** establish
actual page-table movement. Allocation thresholds allowed the destination
copy to succeed and failed only the subsequent source-cleanup allocations.

`c-move-final.log.gz` contains the build and raw observations. The three
cases are:

| cleanup failure | result | records | total pages | locked pages |
|---|---:|---:|---:|---:|
| none | `0x9000` | 3 | 4 | 4 |
| first split | `0x9000` | 2 | 5 | 5 |
| second split | `0x9000` | 3 | 5 | 5 |

The surviving ranges and page offsets match the Rust rows exactly;
`differential.log.gz` is the normalized comparison.

## Rust verification

- `rust-regression-before.log.gz` preserves the pre-fix `Err(-12)` divergence.
- `rust-focused-final.log.gz` passes the locked success/first-failure/second-failure
  regression in the debug profile.
- `rust-retry-final.log.gz` passes the same-object retry control: the first
  attempt retains four records and `locked_vm = 5`; retry retains three records
  and `locked_vm = 4`; teardown reaches zero.
- `rust-candidate-debug.log.gz` and `rust-candidate-release.log.gz` each pass
  119 crate tests: 34 lib, 6 boundaries, 58 mmap integration, and 21 slab
  integration tests, with zero failures or ignores.
- `rust-candidate-clippy.log.gz` passes and `rust-candidate-fmt.log.gz` is empty
  (a successful `cargo fmt --check -p mmap`).
- `oracle.log.gz` passes the stock 26-test suite and all 35 existing C/Rust
  comparisons. Its stock comparison still does not include the new move probe.

The production helper now makes the pinned best-effort source cleanup
explicit. It does not roll back the destination or undo its lock charge when
source cleanup fails; `do_munmap` adjusts charges only for records actually
removed.

## Caller and failure ownership

Fixed-target removal still returns its error before copying. Each segment of a
fixed multi-VMA move is revalidated before `move_vma`; a failed source cleanup
does not bypass that check on the next segment. Shared zero-length duplication
retains its source because the best-effort zero-length unmap has no effect.
The separate `DONTUNMAP` lock-clear write failure and its rollback/dual-error
ownership remain unchanged and open.

## Workspace and remaining gates

The first debug workspace job `a1d9ad17b169` failed before running tests because
the scratch target exceeded disk quota; its raw log is
`workspace-debug-quota-failure.log.gz`.
Retry `f8f411771c32` then stalled in linking after further quota errors and was
interrupted; `workspace-debug-retry-quota-failure.log.gz` preserves that attempt.
Neither attempt ran test result blocks. Bounded retry `4fa9435c306d` and the
fresh `--exercise` run each passed 2,027 tests with zero failures or ignores;
`workspace-debug-bounded.log.gz` and `workspace-debug-exercise.log.gz` preserve
the raw results. Release workspace `96af06f30a4d` also passed 2,027 tests with
zero failures or ignores; `workspace-release-bounded.log.gz` preserves its raw
result with the same bounded settings.

Actual page-table movement, `VM_ACCOUNT` memory accounting, live syscall and
kernel-runtime behavior, affected Miri, and live SMP/IRQ verification remain
open. No closure of the VMA or SMP recovery obligation is claimed.
