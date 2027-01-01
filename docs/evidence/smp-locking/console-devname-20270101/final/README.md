# Final devname image and live controls — 2027-01-01

Job `5ae8a2414c54` exited `0` on live HEAD `fff6ee82…`.  The raw build log,
xtask record, verified image metadata, and exact staged Rust/tools/tests patch
are preserved here.

- Image: `7d785f8aa356998dfd263ec4db7a4517bd0c100a02d9e6d4d644a7c3d2bfce92`.
- `xtask verify` passed; see `verify.log`.
- Staged patch SHA256: `731d2442d96fd662d0d410d317fe340ed61c6b103cbd74ebb328312f38b633eb`.
- No unstaged Rust/tools/tests edits remained at the build launch.

The final image passes `console=00:03:0.0 panic=-1` and
`console=00:03:0.0,115200 panic=-1`.  Both reach orderly shutdown and contain,
in order, the serial banner, association with `"00:03:0.0"`, the `00:03: ttyS0`
report, `printk: console [ttyS0] enabled`, and the init completion marker.  The
selected records match the reference after timestamp normalization.

The nonmatching control `console=00:03:9.9 panic=-1` exits QEMU `99` without an
init marker on both sides, but is **not** a byte-identical differential: the
reference emits a screen-clear escape sequence after `Booting from ROM..`, while
the candidate does not.  This remains an open boot-path/console differential;
the successful devname cases do not close it.  Full Q35 matrix verification is
still required.
