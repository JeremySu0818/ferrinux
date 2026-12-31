# Payload lint comparison

The final unshared-ioperm candidate and a disposable export of `HEAD`
`3a54bfcf40ea66df06a6cc1b8df1385ce0be31e0` were checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

Both runs exited `0` with 46 warnings. Normalized diagnostic multisets match exactly:
`new_or_increased=[]` and `removed_or_decreased=[]`. Raw JSON logs and exit statuses
are preserved here. Task and syscall formatting and Clippy also pass.
