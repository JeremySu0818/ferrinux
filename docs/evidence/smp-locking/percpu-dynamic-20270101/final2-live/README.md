# Final-image dynamic allocation witness — 2027-01-01

Job `61d7bb4f843b` exited `0` with `RAN-TO-END (isa-debug-exit)` on final image
`b69b6c97eb723fe02a6f76e280af914101eb3d86bb8e538fceb447d2a6cbe1ec` and
initramfs `d4afddfef09b712dee1de5b8502c847d850609326bb13ae94facf4c1bedb5e61`.
The raw QEMU log reaches `NPROC:done`.

The first payload request is `size=0x20`, `align=0x8`, `reserved=0`, `gfp=0xcc0`
from `do_kmem_cache_create_tail_transaction`. The first two chunk calls use the
same chunk. Decoding the saved dumps shows allocation bits `[0,35]` before and
`[0,43]` after, with exactly bits `36..43` changed and `free_bytes` decreasing
from `0x7f70` to `0x7f50`. Raw chunk/map dumps, GDB output, QEMU log/metadata,
and the launcher record are preserved here.

This verifies the final image's first real dynamic area and normal completion;
full per-CPU contents, new-chunk/population paths, NPROC parity, and SMP remain
open. The full final matrix is the next gate.
