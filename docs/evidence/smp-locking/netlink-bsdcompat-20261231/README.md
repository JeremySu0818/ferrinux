# Netlink `SO_BSDCOMPAT` — 2026-12-31

Status: the bounded pinned no-op set/zero get operation is implemented. Image
verification, the complete normalized live differential, the corrected full
workspace gate, and the Q35 matrix gate pass.

## Counterexample and owner

The pinned syscall path selects `sock_setsockopt` for `SOL_SOCKET` and reaches
`sk_setsockopt`. After the common four-byte length/import checks, its
`SO_BSDCOMPAT` set branch is explicitly empty. The get branch starts with a
zeroed union, leaves it unchanged for `SO_BSDCOMPAT`, and uses the common
variable-length copy. The previous Rust handlers returned `ENOPROTOOPT` for
both operations. The implementation adds the option to the existing shared
four-byte adapter and returns the pinned zero/no-op result without adding
persistent socket state.

The probe uses zero, one, nonzero, negative, `i32::MIN`, and `i32::MAX` values,
short and bad pointers, and a two-byte get destination. The last case starts
with a `0xff`-filled buffer: the pinned zero integer supplies two zero bytes,
so the observed signed value is `-65536`, while the other two bytes remain
unchanged. This checks prefix-copy behavior as well as the return code.

## Verification state

- The pre-change image `bfa97c4ea1736e60cd5a0de269f8150d5f1cb16de3643c5194466e8099b1dd34`
  and its raw probe logs are preserved in `before/`; the baseline comparison is
  intentionally `DIFF-FAIL` because the old handlers return `-ENOPROTOOPT`.
- Build job `54d2406313c3` exited 0 and produced image
  `4cb3ab426986a2daaf0e920e1a271c202ebc2b77a55a25915805b1dba193b332`;
  `verify.log.gz` records successful `xtask verify`. Supplemental build evidence
  validation is preserved in `build-validation.txt` and `build-validation.meta`.
- The complete normalized reference/candidate transcript is **DIFF-PASS** at
  7,444 bytes per side, including all prior socket controls and the new cases.
- Focused net-core tests pass **46/46** and kernel-syscall tests pass **7/7** in
  debug and release. Net-core Clippy and rustfmt checks pass. The payload
  Clippy invocation encounters a `no_std` panic-strategy error; the actual
  payload build and image verifier pass.
- Fresh workspace job `c8f9f6e4c499` passed **2,371 tests** across 392 result
  groups with zero failures or ignored cases and `Exit 0`; its header matches
  the four corrected Rust inputs. `RUN-workspace-corrected.log.gz` and
  `workspace-inputs.txt` preserve the result. Supplemental workspace evidence
  validation is preserved in `workspace-validation.txt` and
  `workspace-validation.meta`. Corrected matrix job
  `83f4d0b70d31` passed **20/20 DIFF-PASS** with one attempt per boot on image
  `4cb3ab42…`; all eight raw boot logs reached completion without a model panic. Supplemental
  matrix validation is preserved in `matrix-validation.txt` and
  `matrix-validation.meta`.

## Reproduction

```sh
python3 docs/evidence/smp-locking/netlink-bsdcompat-20261231/compare_bsdcompat.py \
  docs/evidence/smp-locking/netlink-bsdcompat-20261231/before/reference.log.gz \
  docs/evidence/smp-locking/netlink-bsdcompat-20261231/rust-after.log.gz
```

The probe source and its exact initramfs are preserved beside this record. The
reference kernel remains at pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
