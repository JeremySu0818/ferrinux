# Release workspace gate — 2027-01-01

Job `ab8d7b0b50be` exited `0` with the correctly scoped command
`cd rust && cargo test --workspace --release --locked` on live HEAD
`f2a9a103f22c113d19c2b61581534084f6472712`.

The original raw log is `workspace-release.log`. Independent parsing found
426 result targets, 2,657 passed tests, zero failed tests, and zero ignored
tests, matching the debug gate's counts. No unstaged `rust`, `tools`, or
`tests` changes remained. The earlier root-directory invocation is retained
separately as `workspace-release-root-attempt.log` and is not counted here.
