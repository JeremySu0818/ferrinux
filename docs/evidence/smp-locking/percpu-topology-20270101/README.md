# x86 early-topology per-CPU publication — 2027-01-01

## Implementation and final identity

The payload now has real `.data..percpu` templates for `x86_cpu_to_apicid` and
`x86_cpu_to_acpiid`. Early topology registration writes the existing early maps;
`setup_per_cpu_areas` copies both values into every possible embedded unit,
verifies the stores, and retires the early-pointer state. Later native AP kick,
CPU-device, and hotplug paths read or update the published per-CPU instances.
The persistent `cpuid_to_apicid` table remains distinct, as required by
`head_64.S` and `topology.c`.

Final image: `32ab02fe266f212b3fc4ac192ca211a3b035cc51d800c09a3f7037f2ceacc67d`.
Build record and `xtask verify` output are in `build/`. The payload section is
`0xa0` bytes with five templates; this is derived from the actual linker output,
not substituted reference geometry.

## Verification

- Definitive debug job `fa81e8e0b6dd` and release job `51dcfd081b08` each passed
  **2,664 tests**, with zero failures and zero ignores. Their staged and current
  Rust/tools/tests input SHA256 was
  `9723976dcab227740fc8c0948863d0de2a7090de06b319d5ceb8511c093340bb`.
  Raw logs and driver receipts are preserved here.
- Q35 matrix job `ee8d281775d2` passed **20/20** comparisons, with every boot on
  attempt 1. See `final-matrix/`.
- The normal four-CPU boot reaches orderly shutdown. The pre-kick GDB probe in
  `live/` corrupts only early-map CPU 1 to `0xffffffff`; all three secondary
  kicks still read published APIC/ACPI ID `1`, and the guest exits `99` with the
  init marker. The GDB disconnect after guest exit is retained explicitly in
  the raw log; it is not a kernel failure.
- The baseline counterexample in `baseline/` shows the pre-change fixed-array
  AP-early reader halting after the same style of early-map corruption. A later
  source audit corrected that caller to the persistent `cpuid_to_apicid` table;
  the final pre-kick probe tests the distinct native-kick per-CPU path.
- Four-CPU removal matches the pinned reference: possible/present/online masks
  change from `0xf` to `0xb`, with the same OST sequence and remaining QMP CPU
  set. The independent state probe also verifies that persistent and retired
  early IDs remain unchanged, published APIC ID 2 becomes `0xffffffff`, and
  published ACPI ID 2 remains `2`. Remove/reinsert aborts QEMU with `-6` in both
  implementations and remains an open control limitation; see `hotplug/` and the
  earlier hotplug evidence.

## Limits and open gates

Clippy exits `101` on the payload's pre-existing denied `redundant_comparisons`
at `main.rs:42826`; the new snapshot-loop warning was removed, and no new
topology-helper diagnostic remains. The payload's existing formatting and
no-std-unwind lint debt is not claimed as clean.

The complete reference `.data..percpu` variable set, new-chunk creation and
population, exact NPROC/reservation geometry, dynamic registry storage, live
SMP/RCU/interrupt behavior, exact MMIO/console boundaries, and successful
hotplug reinsertion remain open. This is a bounded per-CPU topology milestone,
not full rewrite completion. Earlier superseded debug receipts are retained for
audit and are not acceptance evidence.
