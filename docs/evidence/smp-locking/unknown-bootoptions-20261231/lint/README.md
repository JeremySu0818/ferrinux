# Payload lint comparison

The candidate and a temporary `HEAD` export were both checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

The disposable baseline export received only xtask's ignored generated
`build_info_gen.rs`, which is not present in a clean `git archive`.  No candidate
source or image was changed for this comparison.  Both runs produced the same
46 warning/error diagnostics after normalizing file names and source locations;
`comparison.txt` records empty new/increased and removed/decreased sets.  Raw
JSON logs are preserved beside this note.  The touched `init` and `cmdline`
crates are independently Clippy-clean.
