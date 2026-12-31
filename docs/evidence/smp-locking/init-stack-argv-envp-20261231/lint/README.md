# Payload lint comparison

The candidate and a disposable `HEAD` export at `b3e648a201365aeb3a59edc72ec75a5da1b18eee`
were both checked with:

```sh
cargo clippy --locked -p kernel-x86-64 --target x86_64-unknown-none --all-targets --message-format json
```

The baseline export received only xtask's ignored generated `build_info_gen.rs`.
No candidate source or image was changed for this comparison. Both runs produced
46 warning diagnostics. After normalizing package paths and source locations,
the diagnostic signatures match exactly: `new_or_increased=[]` and
`removed_or_decreased=[]`. Raw JSON logs are preserved beside this note.
The touched `fs-binfmt-elf` crate is independently Clippy-clean; its plain log is
`binfmt.log`.
