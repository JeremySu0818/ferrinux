# Payload lint comparison

The final candidate and a disposable export of `HEAD`
`618a3c5f773bf97ae9b6d1670c21f99c73bb1c66` were checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

Both target runs exited `0` and produced 46 warnings. The baseline export contains
only `rust/` from `HEAD` plus xtask's ignored generated `build_info_gen.rs`; no
operator-only files were accessed. After normalizing checkout paths and source
locations, the diagnostic multisets match exactly: `new_or_increased=[]` and
`removed_or_decreased=[]`. Raw JSON logs and exit statuses are preserved beside
this note.

The touched `acpi-parse` source and test file pass `rustfmt --check`. The payload
has pre-existing formatting differences; only the new lines were normalized, and
no unrelated formatting or lint debt was changed.
