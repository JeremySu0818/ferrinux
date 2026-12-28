# DONTUNMAP failure ownership regressions — 2026-12-29

Base implementation: `0e8e27a4df5c4a7cb88f22dcc994586a9db6c973`.
Pinned Linux: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

The candidate patch changes only the test-only `FailSetStore` fixture and adds
two regressions. It does not change production VMA cleanup semantics. These
are distinct from the existing `mremap_source_cleanup_failure_can_retry_without_double_charge`
test, which covers non-DONTUNMAP source-unmap cleanup; the new cases inject a
source lock-clear `set` failure after the destination copy. Every changed
hunk is inside the `#[cfg(test)]` module; no production VMA operation is edited.

## Observations

- Two source lock-clear failures leave source and destination present, both
  locked, with `map_count=2` and `locked_vm=2`.
- A third identical request succeeds after the injected failures: the source
  lock mask is cleared, the destination remains locked, and `locked_vm=1`.
  The fixed-move caller unmaps the old destination before copying, so retries
  do not accumulate a destination charge.
- A destination removal failure preserves both records and `locked_vm=1`;
  a later successful retry and teardown reach `map_count=0` and `locked_vm=0`.

## Verification

A clean export of the committed HEAD with only this patch passes all 121 mmap
tests in debug (`debug.log.gz`) and release (`release.log.gz`). The live
post-revert crate suite also passes 121 tests in debug (`live-debug.log.gz`)
and release (`live-release.log.gz`). The final live release workspace also
passes 2,038 tests (`workspace-release.log.gz` and
`workspace-release-job.json`). The full live debug workspace passes 2,038 tests
(`workspace-debug.log.gz`); the complete clean export also passes the same
count (`workspace-clean-debug.log.gz`). Formatting and Clippy pass
(`clippy.log.gz` and `live-clippy.log.gz`). The earlier fixture-error attempt
is retained in `fixture-failure.log.gz`; it was corrected before the clean run.

Real page-table movement, `VM_ACCOUNT`, Maple Tree, and live syscall
verification remain separate open gates. Dual-error ownership when both
destination and source cleanup can fail still requires a dedicated transaction
analysis; this patch does not claim to resolve it.
