# Payload lint comparison

Candidate and `HEAD` (`80f8996b`) were checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

The disposable baseline export contains only xtask's ignored generated
`build_info_gen.rs`.  Both runs produced the same 46 diagnostics after
normalizing file names and source locations; `comparison.txt` has empty
new/increased and removed/decreased sets.  Raw JSON logs are preserved.  The touched `printk` crate is independently Clippy-clean.
