# CPU remove/reinsert and XArray callback ownership

## Valid remove/reinsert differential

With `-smp 3,maxcpus=4`, CPU1 was deleted and then re-added with the same
`core-id=1` on both the pinned reference kernel and Rust image
`86357050afb90e10fe9dea7621276a07c44f8a5a4dd687de7b30e2da753b9e18`.
Both QEMU runs exited cleanly after the probe's explicit `quit`. The guest
emitted `ACPI: CPU1 has been hot-added` after re-add. The reference also
emitted `smpboot: CPU 1 is now offline` during deletion.

Independent mask observations matched at every stage:

| stage | possible | present | online |
|---|---:|---:|---:|
| before | `0x7` | `0x7` | `0x7` |
| after delete | `0x7` | `0x5` | `0x5` |
| after re-add | `0x7` | `0x7` | `0x5` |

Thus registration after re-add does not implicitly online the CPU. QMP also
reported the expected delete events (`source 3/status 132`, then
`source 3/status 0`) and the re-add `source 1/status 0` event. Raw QMP and
serial streams are preserved as `remove-reinsert-*.log.gz`.

The earlier `-smp 4,maxcpus=4` control started with every possible CPU already
present. Re-adding the deleted `core-id=1` aborted QEMU on both implementations;
it is not a valid guest differential and is not used as acceptance evidence.
A fresh `core-id=4` was correctly rejected as outside the `0:3` range.

## XArray current-CPU regression

The new `node_free_uses_current_task_cpu` test performs a real XArray store and
erase on modeled CPU1. Before the fix it failed with CPU0 owning two callbacks
and CPU1 owning none. After changing `xa_node_free` to project
`this_cpu_ptr(&rcu_data)` through `task::current_cpu()`, it passes with CPU0
empty and both callbacks on CPU1. The before/after logs are preserved.

The existing `offline_owner_preserves_reader_and_migrates_callback` regression
now uses that real XArray producer instead of a hand-built `RcuHead`. With a
reader open on CPU1, both XArray node-head identities migrate to CPU0 during
the production `cpuhp_offline_with_owner` walk, the source list is empty, and
the reader nesting is preserved. This is host-side production-library evidence,
not a live payload vmalloc caller and not closure of the permanent production
RCU gate.

## Verification boundary

Earlier remove/reinsert probes predated the XArray ownership change. The final
probes on image `4e0a81d6c67f8344c9d702f830e2aac9d855d4160349a0fc727a7d375740ea61`
matched the reference at every stage: possible `0x7`, present `0x7 -> 0x5 -> 0x7`,
and online `0x7 -> 0x5`; re-add did not implicitly online CPU1. Final QMP and
serial streams are preserved as `remove-reinsert-*-final-*.log.gz`.

The affected crate debug and release tests, formatting, and Clippy passed. Full
workspace job `04077ca1f047` passed **2,180 tests with zero failures or ignored
cases**; its raw log and exact staged snapshot were inspected. The payload build
record is `dist/build-record-hotadd-rcu-current-cpu-20261230.json`, and the image
passed `xtask verify` (`payload-verify.log.gz`). Two earlier matrix runs had
truncated serial captures; their independent retries and archives are preserved.
Final matrix job `ea55c420850c` passed **20/20 DIFF-PASS**, with all eight boots
complete on attempt 1, panic-free, and all metadata naming the same image. General
AML, scheduler/IRQ interleaving, `maxcpus>4`,
registry/descriptor lifetime, W+X parity, duplicate `-acpitable`, and the
missing permanent payload XArray producer remain open.
