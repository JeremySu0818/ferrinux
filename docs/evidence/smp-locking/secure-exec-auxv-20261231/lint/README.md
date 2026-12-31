# Payload lint comparison

The corrected secure-exec candidate and a disposable export of `HEAD`
`e37b89b624796974bf92623e1c03d6de93090383` were checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

Both target runs exited `0` and produced 46 warnings. The baseline contains only
`rust/` from that HEAD plus the generated `build_info_gen.rs`. After normalizing
checkout paths and source locations, the diagnostic multisets match exactly:
`new_or_increased=[]` and `removed_or_decreased=[]`. Raw JSON logs and exit
statuses are preserved beside this note. The new `task` tests also pass
`rustfmt --check`, and `cargo clippy -p task --all-targets` exits cleanly.
