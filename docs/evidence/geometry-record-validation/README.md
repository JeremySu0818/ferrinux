# Backed-record geometry validation — 2026-12-28

Base: `35b9db26bed0d1a7cae22ad01d5f021f79112889`; pinned Linux
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

`SlabMmStruct` and `SlabFileTable` store 64-byte records but previously accepted
cache geometries whose `object_size` or `size` was smaller. A 32-byte stride with
offset zero passes freepointer validation but cannot hold such a record, so a
later write could cross object bounds. The constructors now reject that geometry
with `SlabError::RecordGeometryTooSmall(object_size, stride, record_len)` before
allocating the pool.

## Evidence

- `before.log.gz`: the VMA constructor accepted the undersized geometry.
- `vma-after.log.gz` and `file-after.log.gz`: both constructors reject the same
  invalid geometry with the dedicated error.
- `native-after.log.gz`: full affected native suites passed 547 tests.
- `clippy.log.gz`: Clippy passed for `slub`, `mmap`, and `fs-core`.
- `workspace.log.gz`: the staged full workspace gate passed 1,938 tests with the
  recorded blob identity.

The new error variant is a precise Rust-side geometry failure; it does not alter
a Linux C ABI. Valid geometry remains covered by the existing consumer suites.
The release-profile affected-crate run and final live promotion remain separate
verification work.
