# Definitive devname image and live controls — 2027-01-01

Job `e381baef06e9` exited `0` on live HEAD `fff6ee82…`.  The raw build log,
xtask record, verified image metadata, and exact staged Rust/tools/tests patch
are preserved here.

- Image: `be7f86612d0a5d7828f3554cdc7a1b3b6ead58cdcf1506a15703cb2990b7b75f`.
- `xtask verify` passed; see `verify.log`.
- Staged patch SHA256: `32940bc0188e315fc154fe3b93e99536925beef9ec8fa84db9a9c267b6baf17c`.
- No unstaged Rust/tools/tests edits remained at the build launch.

Live Q35 controls all reached orderly shutdown:

- `console=00:03:0.0 panic=-1`
- `console=00:03:0.0,115200 panic=-1`
- `console=00:03:9.9 console=ttyS0 panic=-1`
- `console=ttyS0 console=00:03:9.9 panic=-1`

After timestamp normalization, the selected serial banner, association (where
applicable), report, console-enabled, and init-completion records match the
reference for all four cases.  The full 20-check Q35 matrix is running under
job `411b8a472dde`; its result is not claimed yet.
