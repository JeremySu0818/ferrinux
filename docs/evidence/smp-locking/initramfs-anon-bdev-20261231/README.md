# Initramfs anonymous-superblock device milestone

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final image: `61c3b99f28a1584af8e3a5e8ce4feb2af14597dcfef9dca64a3bd4dbf7dd00f9`.

## Bounded implementation

The fs-core registry now owns anonymous superblock devices through the existing
XArray-backed `unnamed_dev_ida`: lowest-free allocation in `1..=(1<<20)-1`,
`MKDEV(0, minor)`, and return to the IDA on superblock teardown or failed mount
construction. Native `struct stat` uses `new_encode_dev`, rather than exposing
the raw in-kernel device representation. Registry cloning is disabled so a
copy cannot duplicate ownership of those global IDA entries.

The early boot path constructs real tmpfs, nullfs, rootfs, and private-nullfs
superblock/root/mount records in pinned order. The rootfs mount, root dentry,
and superblock handles are retained together. The initramfs table receives that
rootfs device as a distinct `FwFile::dev` value; archive major/minor identity,
ordinary replacement, and hardlink updates preserve the owning device instead
of copying a parser constant. The earlier `dev=0` mismatch is therefore replaced
by a produced value, not a hard-coded `dev=3`.

## Final verification

- Workspace job `6553c88cacf5`: **2,519 passed**, 411 result groups, 0 failed,
  0 ignored. The raw log and staged-input identity are in `RUN-final3.log.gz`;
  earlier candidate logs are retained as `RUN.log.gz`, `RUN-final.log.gz`, and
  `RUN-final2.log.gz`.
- Build job `51a75432e2e7` produced the image above. `ownership-final-build/verify.log`
  records the independent `xtask verify` pass and
  `ownership-final-build/build-record.json` records the exact artifact hashes.
- Final live jobs `988945d92745` (reference) and `8c2a0b84fe39` (Rust) both
  reached orderly shutdown. Every bounded deterministic field matched,
  including `dev=3`, `nlink=3`, `mode=33188`, `size=6`, `blksize=4096`, and
  `blocks=8`. `ino` remains allocator-specific (`1` versus `5`); ctime seconds
  match and nanoseconds differ with execution timing. See `ownership-final-live/`.
- Q35 matrix job `6e33e9d30727`: **20/20 DIFF-PASS**, eight boots reached the
  model on attempt one, no retries, and every metadata image hash matches the
  final image. Complete comparisons, raw logs, and the retry ledger are in
  `ownership-final-matrix/`.
- Hardlink regression job `798b1c7687cb` matches the preserved pinned reference
  after normalizing only allocator-specific inode numbers. File/socket regression
  job `27acf4db425d` matches file fd `3`, socket fd `4`, `distinct=1`, and
  `read=6 data=second`. See `ownership-final-regressions/`.

The `final-*` directories are earlier candidate attempts retained for history;
the `ownership-final-*` directories are the results for the image above.

## Scope and open gates

This is a bounded rootfs-device and mount-producer pass, **not** complete
`struct stat`, VFS, devtmpfs-order, or general initramfs parity. Later mount
allocation order (including the reference devtmpfs device), full inode metadata
and allocator identity, write/open modes, general path resolution, non-regular
VFS lifecycle, links outside the retained regular-file table, full IDA domain
and synchronization, production RCU, and the NPROC geometry conflict remain
open. Other subsystem gates in `PROGRESS.md` are unchanged.

The pre-refactor image `c4730c019ad28cdc8309b121040a794032b7f808a4dd6d5618eef73820076a73`
and its build/live attempts are retained under `pre-refactor/`; they are not the
final candidate. Its immutable-image hash is recorded in
`pre-refactor/image.sha256`; the dist path has since been reused for final
candidates. The fixture and probe source are in `fixture/`.
