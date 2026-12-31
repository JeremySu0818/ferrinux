# Pinned krealloc caller research

The Rust tree has no production `krealloc` caller; only `kmalloc_api` and its
integration tests call it. The pinned Linux tree does have real callers, including:

- `kernel/params.c:650` (parameter metadata growth). Its second
  `krealloc_array` at line 658 and the pointer fixups at lines 677-679 provide a
  concrete future probe for a later allocation failure and stale-pointer
  observation, not just a successful byte copy,
- `kernel/trace/trace.c:2459` (trace format-buffer growth),
- `fs/xattr.c:421` (xattr value growth),
- `kernel/events/uprobes.c:2508` (extra-consumer array growth),
- numerous driver and filesystem users.

These call sites are not evidence of a live Rust differential: their owning
subsystems and allocation producers are not currently mapped to the Ferrinux
payload. A future live probe must select one mapped caller, drive the same old
object through growth and failure/retry, and compare the resulting bytes and
ownership independently. No such caller was added as part of this bounded model
repair, and the live-caller gate remains open.
