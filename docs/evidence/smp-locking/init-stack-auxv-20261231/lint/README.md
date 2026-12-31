# Payload lint comparison

The final candidate and a disposable export of `HEAD`
`4323fa4bcef9bb2282f3a42a41cf5bf117c07464` were checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

Both target runs exited 0 and produced 46 warnings. After removing source
locations and rendered line numbers, the diagnostic multisets match exactly:
`new_or_increased=[]` and `removed_or_decreased=[]`. The baseline export received
only xtask's ignored generated `build_info_gen.rs`.

`cargo fmt --check -p kernel-x86-64` exits 1 on both trees for the same
pre-existing formatting differences after path and line-location normalization.
The host-only Clippy attempt exits 101 with the payload's `no_std` panic-unwind
error and is preserved in `clippy-host.log`. The initial candidate's single new
comment-alignment difference was corrected;
`lint/initial/` preserves that superseded attempt. No unrelated formatting or
lint debt was changed.
