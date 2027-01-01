# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Active obligation: `smp` (`recheck`); related uncommitted E820/ACPI/PCI
repairs remain open.

Earlier E820/ACPI/PCI repairs passed their debug/release workspace gates.
The prior `1e3cf2d5…` image passed matrix `80c83489dcc9` 20/20, but is
historical after the late-attachment guard edit. Debug `203cb906ae9e` and
release `1b24591125bb` each passed 2757 tests on snapshot `f4879a12…`;
focused tests and E820 Clippy pass. Build `9767fc3b2f70`, image verification
`79d6a32f2753`, and full matrix `d3f7a0d86261` passed (20/20). Final review
and a local commit are next. Payload Clippy retains its known no-std error. NPROC remains
DIFF-FAIL (7881); other subsystems remain open. Census: `root-window-census/`.

```sh
python3 tools/tests/context.py smp mm/slub.c:8864-8891 rust/mm/slub/src/init_chain.rs:311-347 rust/mm/percpu/src/dynamic.rs:149-210
```

Earlier snapshots: Git history and docs/evidence/; no closure claimed.
