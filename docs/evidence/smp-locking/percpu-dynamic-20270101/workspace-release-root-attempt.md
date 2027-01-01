# Release invocation scope diagnostic — 2027-01-01

Job `6a6a48b4023f` exited `0`, but its command ran `cargo test --workspace
--release --locked` from the repository root rather than `rust/`. The raw log
contains only 3 result targets and 20 passing tests (16 `decompress-gz`, 4
`xtask`), not the complete Rust workspace. It is retained as a scope-limited
failed gate and is not evidence of a full release-workspace pass.

The correct gate is rerun with `cd rust && cargo test --workspace --release
--locked` on the same frozen inputs.
