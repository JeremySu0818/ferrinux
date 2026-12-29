# Registry dynamic-storage counterexample

The disposable probe copied `rust/mm/slub/tests/slub_init_oracle_dump.rs` to
`rust/mm/slub/tests/registry_cap_probe.rs`, appended a test that ran the normal
init chain, seeded order-0 blocks 3000..3019, and called the production
`kmem_cache_create` for 80 distinct `SLAB_NO_MERGE | SLAB_CONSISTENCY_CHECKS`
caches. The probe file was removed after the run; no production source was
changed.

Command:

```sh
cd rust && cargo test --locked -p slub --test registry_cap_probe registry_cap_probe -- --nocapture
```

The successful cap reproduction is `cap-repro.log.gz`: IDs 43 through 63 were
created, then creation 22 failed with `CacheRegistryOverflow` at 64 entries.
The additional seeded blocks were still present, so this is the registry cap,
not buddy exhaustion. The first two logs, `cap-probe-compile.log.gz` and
`cap-probe-missing-seeds.log.gz`, record the discarded compile and fixture attempts
and are not used as behavioral evidence.

See `../../design/registry-dynamic-storage.md` for the required representation,
lifecycle, failure-atomicity, and shared-reader constraints. The `registry`
row remains `recheck`; this probe does not implement or close dynamic storage.
