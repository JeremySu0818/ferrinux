# Initramfs no-init exec and root-failure milestones

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final image: `a4be4d861aede71e2f324dbf5a5b508a31fb67ac83ac29388c14feb2a21954ae`.

## Bounded implementation

The init path now distinguishes the pinned `init_eaccess` and exec transitions.
A missing `/init` performs a bounded `early_lookup_bdev` over the live loop-disk
registry and takes the `prepare_namespace` `-ENODEV` path before any exec
attempt. An accessible but invalid `/init` returns its actual exec error and
continues through `/sbin/init`, `/etc/init`, `/bin/init`, and `/bin/sh` in the
pinned order. Missing fallback paths are silent `-ENOENT` cases; an existing
failing fallback reports its error.

Exec permission is checked before write-open state. A complete invalid ELF
returns `-ENOEXEC`, a non-executable file returns `-EACCES`, and a clean-EOF
partial body returns `-ETXTBSY` because its initramfs writer is still open.
The existing `allocated_len < len` relation identifies that partial state
without a second flag. Successful fallback execution uses the same ELF loader
and task basename transition as the initial `/init` path.

The root diagnostic is driven by the registry lookup and `ROOT_DEV=0`, not by
a fixture-specific panic sentinel. Full `mount_root_generic` device scanning,
root filesystem population, and panic call traces remain open.

## Verification

- Final staged workspace exercise `workspace-exact/RUN.log.gz`: **2,530 passed**,
  412 result groups, 0 failed, 0 ignored. Release firmware tests also pass.
- Build job `fc8ca82ef4ea` and independent `xtask verify` produced the final
  image above. See `build-exact/` and
  `dist/build-record-initramfs-noinit-final-clean-20261231.json`.
- Seven exact bounded no-init comparisons pass in `differential/`: zero-only,
  partial header, nonempty no-`/init`, complete invalid `/init`, non-executable
  `/init`, and two clean-EOF partial `/init` cases. The comparisons cover the
  root lookup error, exec errno, fallback order, and final panic text, while
  excluding timestamps, debug argument/environment output, and call traces.
  Expected panic runner failures are recorded separately from test success.
- Valid-init control `4596467dfbb7` matches every deterministic full-stat field
  and shuts down normally. Fallback-success control `336d6f325188` and reference
  `16609e1e13ae` both execute `/sbin/init` and match deterministic stat fields;
  see `regressions/`.
- Q35 matrix evidence is in `matrix-final/`; its validation records the final
  image hash, all 20 comparisons, boot attempts, and retries.

## Scope and open gates

This is a bounded no-init exec/root-failure differential, **not** complete VFS,
root-device, non-regular lifecycle, full panic-log, or general rootfs parity.
Other compression/concatenated streams, dynamic storage/IDA, production RCU,
the NPROC geometry conflict, and general initramfs behavior remain open. The
bounded root lookup covers the live loop-disk registry only; other block-device
and mount paths remain unimplemented.

Pre-fix model panics, the first registry candidate, interrupted boot windows,
and the missing-parent fallback fixture are retained under `attempts/`; they
are not final differential evidence. Reference logs, fixtures, raw Rust logs,
job receipts, comparisons, and retry ledgers are preserved in adjacent
directories.
