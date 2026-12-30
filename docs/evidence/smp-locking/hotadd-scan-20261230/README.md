# Initial ACPI processor scan / disabled-CPU hot-add — 2026-12-30

Status: candidate differential verification is complete; local commit is
pending.  This is a partial initial-scan hot-add unit; `smp` remains
active/`recheck`, and production outgoing-CPU RCU/uevent is not claimed.

## Counterexample and ownership

The pinned `acpi_scan_init` registers the processor scan handler and then walks
the ACPI namespace.  `cpu_dev_init` has already registered present CPU devices,
but an online-capable, initially disabled CPU still needs the real
`acpi_processor_get_info`/`acpi_processor_hotadd_init` path.  The Rust payload
had no corresponding caller after `mb38f_interrupt_link_window`, so the
reference's `ACPI: CPU3 has been hot-added` was absent.

The disabled fixture is `noioapic-disabled-cpu3.cpio` (SHA-256
`07010abe407179901076fd8250dbc1e3efc649afc27616ec2e379a74d8cff049`).  Its
reference log allows `3 present CPUs plus 1 hotplug CPU`, brings up three CPUs,
and later emits the CPU3 hot-add event.  The pre-fix Rust log has the same
topology and PIC routing but no event.  The normal all-enabled fixture
(`be068436283749f6b45b0df6e9d327ff8ef7df934447a14e7501564471d3cc1c`) must not
emit a new hot-add line.

The candidate adds a namespace scan after `mb38f_interrupt_link_window` and
before `mb39f_l4_initcall_window`.  It skips absent namespace objects and
present CPU devices, calls the existing `f13_device_check`/`f13_attempt_hotadd`
operation for the remaining entries, and fails loudly on scan errors.

## Verification

Build job `1a84465a0f02` produced image
`71a20ee15a91c4ec7aa7649d7116afe4a5493a0903cadd06aa7f757fc2a9d4c6`;
`xtask verify` and target Clippy passed with the prior warning multiset.
Workspace job `79ae230b5f38` passed 2,248 tests.  Fresh disabled and normal
boots match all 15 and 14 selected observations respectively in
`compare-disabled.txt` and `compare-normal.txt`: CPU3 is hot-added only in the
disabled fixture, and both reach orderly shutdown without a model panic.
Matrix job `be7c1a42cb9e` passed 20/20 with eight first-try boots; raw output
is under `matrix-final/`.

Production outgoing-CPU RCU/uevent, full scheduler/IRQ interleaving, and the
other SMP gates remain open; no complete hot-add or SMP parity claim is made.
