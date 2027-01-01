# Final lint/safety candidate build — 2027-01-01

Job `feb59830cdb7` exited `0` on live HEAD
`f2a9a103f22c113d19c2b61581534084f6472712`. The raw build log and xtask
record are preserved here, and `verify.log` records a successful image-format
verification.

Tested image: `b69b6c97eb723fe02a6f76e280af914101eb3d86bb8e538fceb447d2a6cbe1ec`.
The exact staged Rust input patch is `tested-inputs.patch` (SHA256
`5637dcac83201eea54e722c3fe038098e832fda457a22e45e006952e65b74ea6`).
No unstaged `rust`, `tools`, or `tests` changes remained when it was captured.

This is the candidate for the final live allocation probe and full Q35 matrix.
Build and image-format verification alone do not close those gates.
