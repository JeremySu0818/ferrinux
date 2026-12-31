# Small blacklist-value probe (attempt; no page delta)

The four jobs `778e0fe57973`, `c790ab86f322`, `bce2918a01be`, and
`167fd0b9d747` completed with exit 0 and `NPROC:done`. The raw serial logs,
`.log.meta` files, runner receipts, and job receipts are retained here.

Both command lines are 50 bytes after the common prefix:

- `console=ttyS0 panic=-1 nokaslr initcall_blacklist=`;
- `console=ttyS0 panic=-1 nokaslr x.=xxxxxxxxxxxxxxxx` (a dotted,
  unused-option control).

The reference and Rust images and the initramfs hashes match the pinned
artifacts recorded in the metadata. Reference `CUR=MAX=7881` in both cases;
Rust `CUR=MAX=8029` in both cases. `RC=0`, `BADRC=-22`, and `NULLRC=-14`
match on both sides. No model panic occurred.

This is **not a differential pass** and does not prove that the blacklist
handler was absent. The allocations are small relative to the page-quantized
`memblock_estimated_nr_free_pages` observation, so equal NPROC values are the
expected possible outcome. A larger same-length value is required to cross a
page boundary and make the allocation producer observable. The existing
cross-image NPROC DIFF-FAIL remains open; no value was synthesized or used as
a substitute for a real producer.
