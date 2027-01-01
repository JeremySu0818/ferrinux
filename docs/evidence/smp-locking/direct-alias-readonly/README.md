# Kernel image direct-alias write protection

The pinned `mark_rodata_ro` calls `set_memory_ro`, which clears RW and dirty.
`cpa_process_alias` repeats that change on the direct alias without changing
NX. Previously the Rust identity text mapping was read-only after boot, while
the direct alias of the same physical text page remained writable.

The live boot owner now walks the existing direct-map tables and protects the
same physical interval as the primary mapping. A partial large leaf is split
using a new buddy-backed kernel page-table frame. The split preserves each
frame and its original effective access and cache flags. A TLB invalidation
follows each published split before changing child permissions. A final
invalidation retires stale access rights. The payload's APs are parked on
their low mappings during this operation.

The 2 GiB Q35 GDB observations resolve the actual physical text and data
frames through both mappings. Text writability at the high alias changes
from 1 to 0, matching pinned Linux. Text stays executable only through the
primary mapping. Data stays writable and NX on both aliases. The host tests
exercise a 1 GiB to 2 MiB to 4 KiB split and a partial allocation failure with
retry. All 33 arch-x86-mm tests pass in debug and release. The staged workspace
passes 2,802 tests, the image builds and verifies, and Q35 passes 20/20.
The x86-mm fmt and Clippy checks pass. Payload diagnostics retain the existing
formatting differences and host no-std unwinding error.

The run archive contains the GDB commands and reads, build identity, full
raw boot matrix and the result. Linux retains a larger leaf over text in the
measured image because its protected extent is aligned differently. General
CPA, SMP shootdowns and Linux `ptdesc` accounting remain open.
