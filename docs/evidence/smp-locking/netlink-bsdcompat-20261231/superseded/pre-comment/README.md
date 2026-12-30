# Superseded pre-comment build and workspace receipts

These files preserve the candidate built and tested before the final review
corrected a stale comment in `rust/arch/x86/kernel/kernel-x86-64/src/main.rs`.
The implementation and probe results were valid for object ID
`8760b5c6619c284af131fcbe695aebc955faae29`, but the corrected source has object
ID `abba2a1cd8d9e8ba26f6ac399d9edc9cd762c726` and requires fresh build,
workspace, and matrix receipts.

The preserved image is `cd112df3e2d93c5b55a7240f94ab472d6daa1a00098e9ca31c329eab4dc1626f`.
Build job `46a59343cd16` and workspace job `c7605c17cc7f` were reviewed and
acknowledged for that older source snapshot. They are not final evidence for
the corrected source.
