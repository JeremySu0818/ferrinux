# HPET firmware resource producer

The pinned `acpi_parse_hpet` path allocates `sizeof(struct resource) + 9` =
73 bytes, initializes an inline `HPET %u` name and a 1 KiB memory range, and
inserts that same record from `hpet_insert_resource` as a level-7 late
initcall. The Rust payload now performs the real memblock allocation and
late external-record insertion; host regressions cover all sequence values,
layout, exact-range re-homing, conflicts, and the null-resource return.

Image `9298ab6c…` builds and verifies, focused HPET tests and debug/release
workspace gates pass 2,782 tests, and matched pinned-QEMU probe boots complete.
The matched live reservation/resource-link differential and clean 20/20 full
matrix pass. NPROC remains `DIFF-FAIL` (candidate 8028 versus reference 7881);
broken-HPET families, exact reservation geometry, and general SMP/RCU work
remain open. Evidence:
`docs/evidence/smp-locking/nproc-node-identity-20270102/hpet-resource-producer-20270102/`.
