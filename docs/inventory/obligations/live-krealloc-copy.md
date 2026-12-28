# Krealloc replacement cleanup

Status: open source audit, not a claimed Linux differential. The unmodified
`kmalloc_api_tests` baseline passes 6/6; see
`docs/evidence/allocator-recovery-20261228/krealloc-api-tests.log.gz`.

Pinned `krealloc_node_align_noprof` allocates a replacement, copies with an
infallible `memcpy`, and frees the old object only when the replacement is
non-null and distinct (`mm/slub.c:7034-7058`). Rust `krealloc` performs the same
high-level sequence but uses fallible `copy_backing` after `kmalloc` succeeds.
If that copy returns an error, the current `?` returns without releasing the new
allocation. The old object remains allocated, but the replacement is leaked.

Required cases before closure:

1. Valid slab growth copies the old bytes, frees the old object exactly once,
   and returns the replacement.
2. Replacement allocation failure preserves the old object and returns `None`.
3. A model-only copy failure frees the replacement exactly once, preserves the
   old object and its bytes, and leaves no new slab or large-allocation record.
   Cleanup must resolve the replacement's cache through `virt_to_slab` and
   `slabmem::cache_id` (or the large-allocation branch) and preserve the original
   copy error if cleanup succeeds.
4. Failure of the old-object free after a successful copy has explicit ownership
   for both objects and a retry path; do not double-free or lose either identity.
5. Large-object growth retains the documented `KreallocLargeGrow` boundary and
   does not alter the old allocation.

The repair must preserve the existing public result type and old-object ownership
on every error, with a real `kmalloc_api` caller and failure-injection evidence.
