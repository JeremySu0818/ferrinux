# Current state

**Incomplete.** Linux v7.3.9 pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`
in `../ferrinux-ref/linux`. **Active ID `smp`** blocks `workers` and stays
**recheck**.

Continue on main. RCU barrier and SLUB callback queues remain separate. The
bounded event-1 hot-add device-check repair remains historically verified by
workspace job `846f25b9597c` and matrix job `ad8666fbff91`; those results do not
cover the current candidate.

The current staged, uncommitted candidate adds uncompressed-initrd ACPI
overrides, correct FADT minor-revision decoding, possible-versus-present CPU
registry counts, and successful hot-add registration/binding. The uncompressed
reference/Rust probe emits the same override addresses, `CPU3 has been hot-added`,
and `_OST` source 1/status 0. The independent state probe shows possible `0xf`,
present `0x7 -> 0xf`, and online `0x7` unchanged; the normal control remains at
`0x7` with the expected mapping diagnostic. Current image `86357050…` is built
and verified. Fresh reference GDB traces also show registration publishing
present `0xf` without calling `cpu_up`; the earlier assumption of an automatic
online transition is therefore recorded as contradicted, not implemented.

Final workspace job `cb170c17381e` passed 2,179 tests with zero failures or
ignored cases and was ACKed after raw-log and exact-input review. Matrix job
`39d07760de78` failed 18/20 on two truncated serial captures; both boots passed
independent retries, and full retry job `2930454692bc` passed 20/20 DIFF-PASS
with eight complete, panic-free boots on attempt 1 and image `86357050…`.
Next: finish the staged review and make a local Conventional Commit. Permanent live RCU production,
remove/reinsert, general AML, scheduler/IRQ interleaving, `maxcpus>4`, registry/
descriptor lifetime, and W+X parity remain open. The earlier disposable XArray
probe is not production evidence. Insertion re-add still aborts inside QEMU in
both disposable controls before a `device_add` response.

```sh
python3 tools/tests/context.py smp kernel/rcu/tree.c:4523-4571 rust/kernel/rcu/src/gp.rs:3170-3260 rust/kernel/rcu/tests/offline_tests.rs:62-130
```

Context maintenance isolation and page refresh passed 40 tooling tests.
Jobs: docs/engineering/job-delivery.md.
