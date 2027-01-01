# Frozen-image Q35 boot — 2027-01-01

Job `69c0aca342e7` exited `0` with runner verdict `RAN-TO-END
(isa-debug-exit)`. The raw log reaches `Run /init` and `NPROC:done`.

Tested image: `aa49693ab1644f41f06204f35cf64fe6d51e442533214f521dde593152edc2bb`.
Initramfs: `d4afddfef09b712dee1de5b8502c847d850609326bb13ae94facf4c1bedb5e61`.
Q35, 2048 MiB, four CPUs, `console=ttyS0 panic=-1 nokaslr`; exact conditions
are in `qemu.log.meta`.

The GDB log proves the first payload request was `size=0x20`, `align=0x8`,
`reserved=0`, `gfp=0xcc0`, called from
`do_kmem_cache_create_tail_transaction`. The script then failed on an invalid
`%#u` format modifier and detached before the chunk dump. This is a boot pass
with an incomplete internal witness, not a successful before/after chunk
capture. The corrected probe is tracked separately; NPROC and SMP parity remain
open.
