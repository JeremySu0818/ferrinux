# Full-stat baseline

Reference job `3aa86d83b3c0` and pre-change Rust job `7b73b882d61c` used the
same `/tmp/opencode/stat-full.cpio` fixture (SHA-256
`e14ebc4c25756c537b125c7cc587447e1fe314ad0c8858c1e7142097597f6238`)
and the pinned reference/current Rust images respectively. Both reached init
and orderly shutdown.

For `/a`, the reference reported `dev=3`, `ino=5`, `nlink=3`, `mode=33188`,
`uid=0`, `gid=0`, `rdev=0`, `size=6`, `blksize=4096`, `blocks=8`, zero
`atim`/`mtim`, and a live `ctim`. The pre-change Rust producer reported the
same mode/ownership/size/blksize but `dev=0`, `ino=1`, `blocks=0`, and zero
`ctim`. Absolute inode numbers are allocator-specific; the device and ctime
producers are separate open obligations. The fixture and raw receipts are in
`reference/`, `rust-pre/`, and `fixture/`.

The bounded follow-up derives block count from `simple_getattr`'s page-cache
page count and retains archive uid/gid/mtime. It does not assign an anonymous
superblock device or synthesize a ctime clock.
