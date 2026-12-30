# Rejected unknown-MPC probe: injection after the walk

Job `2a4ea205e01f` exited 0 and verified the physical-mode write and complete
modified table/checksum, but `dump_seen` is false. The probe stopped after the
`MPTABLE: APIC at:` header, by which time the pinned late MPC walk had already
consumed the original entries and registered the original IO-APIC. The raw job
output, reference log, probe result, and before/after memory images are
preserved here.

This is not a differential oracle. The next probe stops at the preceding
`ACPI: HPET id:` line, before the late MPS walk, and repeats the verified
injection.
