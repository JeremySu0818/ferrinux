# Payload lint comparison

The candidate and a disposable `HEAD` export at `0676b8e6aed91ac7393c7feda54ffbb35aaf8c7a`
were checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

The baseline export received only xtask's ignored generated `build_info_gen.rs`.
Both runs produced 46 warning diagnostics with identical normalized signatures:
`new_or_increased=[]` and `removed_or_decreased=[]`. Raw JSON logs are preserved
beside this note.
