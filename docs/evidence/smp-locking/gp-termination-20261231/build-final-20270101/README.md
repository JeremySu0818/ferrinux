# Final user-#GP candidate build

Final candidate image: `c2cf1deb5f3e89ab51db64a840c71b6707a8b1490fe3f1f0947c6e98d0bd1dcd`.

Job `3afccf9ff7ce` passed with exit 0. The raw build log, job record, and
build record are retained here. `cargo run --locked -p xtask -- verify
dist/ferrinux-mb1-x86_64.bin` passed, including the image round-trip and
boot-header checks. The build has the same eight pre-existing payload warnings
as the preceding candidates; no new warning class was introduced by the
checked-arithmetic repair.

The exact set-ID differential and a fresh Q35 matrix are required before any
closure claim. Earlier images and their failed or superseded evidence remain
in this directory for comparison.
