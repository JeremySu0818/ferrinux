# Focused 4096 MiB boot diagnostic — 2027-01-01

Job `f364891e61d4` exited `0` with `RAN-TO-END (isa-debug-exit)` on the same
frozen image `aa49693ab1644f41f06204f35cf64fe6d51e442533214f521dde593152edc2bb`
and matrix initramfs `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.

The raw log reaches `FERRINUX-INIT: done, requesting orderly shutdown`. GDB
records SLUB entry and the first `size=0x20`, `align=0x8`, `reserved=0`,
`gfp=0xcc0` payload allocation from `do_kmem_cache_create_tail_transaction`.
No fail-loud sentinel was hit. This focused pass shows that the earlier
`reg4096` matrix timeout was intermittent; it does not close the failed matrix
or any NPROC/SMP gate. The failed matrix and this reproduction are both retained.
