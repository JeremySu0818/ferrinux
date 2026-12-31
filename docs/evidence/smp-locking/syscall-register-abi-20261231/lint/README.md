# Payload lint comparison

The candidate and a disposable export of `HEAD` `eacc9a4f074ae2502d9fe715d3a7e21a52e26760`
were checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

Both target runs exited 0 and produced 46 warnings. After removing source
locations and rendered line numbers, the diagnostic multisets match exactly:
`new_or_increased=[]` and `removed_or_decreased=[]`. The baseline export received
only xtask's ignored generated `build_info_gen.rs`.

`cargo fmt --check -p kernel-x86-64` exits 1 on both trees for the same
pre-existing formatting differences after path and line-location normalization.
The host-target Clippy attempt exits 101 with the payload's `no_std` panic-unwind
error; the target-aware run is the applicable payload check. Raw logs are preserved
here; no unrelated formatting or lint debt was changed.
