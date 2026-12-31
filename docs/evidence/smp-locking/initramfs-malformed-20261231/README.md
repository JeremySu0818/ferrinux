# Initramfs malformed-boundary evidence

The corrected final candidate is in `final/`; its image is
`2ec22ef85367d58205f8b733b30533b12f91fcb844bfda834f380dc7ad2ff50c`.
The earlier candidate in this directory's root used image `3b207b55…` and
missed the pinned `broken padding` diagnostic. Its workspace and matrix
receipts are retained only as historical attempts, not as final verification.

See [final/README.md](final/README.md) for the implementation scope,
20 raw/gzip differential groups, verification receipts, and the remaining
open gates. Raw reference, pre-fix, post-fix, fixture, workspace, and Q35
records are preserved without normalizing away the open mismatches.
