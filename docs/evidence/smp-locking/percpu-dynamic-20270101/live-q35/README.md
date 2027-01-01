# First dynamic per-CPU allocation — Q35 witness

Job `2d9ebf291297` exited `0` with `RAN-TO-END (isa-debug-exit)` on the frozen
image `aa49693ab1644f41f06204f35cf64fe6d51e442533214f521dde593152edc2bb` and
initramfs `d4afddfef09b712dee1de5b8502c847d850609326bb13ae94facf4c1bedb5e61`.
The raw QEMU log reaches `NPROC:done`.

The first payload call is recorded in `gdb.log` as `size=0x20`, `align=0x8`,
`reserved=0`, `gfp=0xcc0`, from `do_kmem_cache_create_tail_transaction`.
The first two `DynamicChunk::alloc_from_chunk` calls use the same chunk
`0x7ffd4a40`. Decoding the saved dumps shows:

- before: `free_bytes=0x7f70`, allocation bits `[0,35]` set;
- after the first area: `free_bytes=0x7f50`, allocation bits `[0,43]` set;
- changed bits are exactly `36..43`, the eight 4-byte units of the 32-byte
  request, beginning at the chunk's 144-byte hidden prefix.

`chunk-before.bin`, `chunk-after-first.bin`, `alloc-before.bin`, and
`alloc-after-first.bin` are the raw 128-byte chunk and first-128-byte map
captures. This proves a real first-chunk area transition and normal guest
completion. It does not establish full per-CPU contents, new-chunk creation,
NPROC parity, SMP behavior, or the remaining allocator/console gates.
