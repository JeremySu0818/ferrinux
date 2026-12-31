# Payload lint comparison

The final inline candidate and a disposable export of `HEAD`
`ff07fa6698cf089477c8b9ab75c53d15c2d0ba68` were checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

Both runs exited `0` and produced 46 warnings. After normalizing checkout paths
and source locations, the diagnostic multisets match exactly: `new_or_increased=[]`
and `removed_or_decreased=[]`. Raw JSON logs and exit statuses are preserved here.
The `task` crate also passes `cargo fmt --check -p task` and
`cargo clippy --locked -p task --all-targets`.
