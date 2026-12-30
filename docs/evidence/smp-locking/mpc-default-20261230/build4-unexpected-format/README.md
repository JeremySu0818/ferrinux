# Build4 input-identity rejection — 2026-12-30

Job `0afe395b9e31` exited 0 and produced image
`2e3d4a535e64ce393ec7843eb5630411418361515e65d35a87d772ee013b4bb2`, but it is
not used as a verified candidate.  The input audit found unstaged formatting
changes in `rust/arch/x86/kernel/apic/src/ioapic_resources.rs`,
`rust/arch/x86/kernel/apic/tests/f21_wakeup_tests.rs`, and
`rust/arch/x86/kernel/apic/tests/ioapic_resources.rs`.  They were clean at
startup and were side effects of the package-wide `cargo fmt -p apic` command,
not intended migration inputs.  The files have been restored to HEAD.

The raw log, build record, and job receipt are preserved here.  A fresh build
is required after the input audit; this image is not an oracle for the default
MPF or no-IRQ claims.
