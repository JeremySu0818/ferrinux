# User-#GP prefix candidate build

Candidate image: `d804d0a569ffdc75c81fe3dd18b4a64e01fbc9803e48871412a3993c859f9356`.

Job `b274657f110f` passed with exit 0. The raw build log and job record are
retained here. `cargo run --locked -p xtask -- verify
dist/ferrinux-mb1-x86_64.bin` also passed, including the image round-trip and
boot-header checks. The build has the same eight pre-existing payload warnings
as the preceding candidate; the two new `static_mut_refs` warnings from the
first candidate were removed before this build.

This is a build and image-integrity result, not a full GP parity claim. The
exact differential and its remaining SP/trace/core-dump/VMA gaps are recorded
in `../probe-prefix-20270101/`.
