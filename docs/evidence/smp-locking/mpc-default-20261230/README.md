# Default MPS configuration and fallback — 2026-12-30

Status: **tested default/no-IRQ cases are verified; overall rewrite remains
incomplete**.  `smp` remains active/`recheck`.  This is not a fallback-completion
or full-SMP-parity claim.

## Pinned reference oracles

All probes use QEMU 11.1.4, q35, `-smp 4`, `nokaslr`, the pinned kernel
`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`, and the
`noioapic-all-enabled.cpio` initrd.  Reset-paused hardware breakpoints and
QEMU physical-memory mode are verified in each `probe.json`.

- `reference-type1/`: MPF `feature1=1`, checksum repaired.  The reference
  prints `Default MP configuration #1`, processors 0 and 1, and the live
  IO-APIC at `0xfec00000`; it reaches orderly shutdown with one package/die
  and four present CPUs.
- `reference-type5/` is the corresponding type-5/ELCR oracle.  It additionally
  prints the ISA/PCI ELCR fallback and `Using ELCR to identify PCI interrupts`.
  Its raw log and MPF images are preserved in `reference-type5/`.
- `reference-noirq/`: each of 13 `MP_INTSRC` entries is changed to an
  equivalent-length `MP_LINTSRC` entry and the MPC checksum is repaired.  The
  reference logs `BIOS bug, no explicit IRQ entries, using default mptable.`
  and reaches orderly shutdown with four present CPUs.
- `reference-type3/`, `reference-type4/`, `reference-type6/`, and
  `reference-type7/` cover the EISA, unknown-low-type, EISA/PCI, and
  unknown-high-type branches.  Their Rust sequences also match.  Type 2 is a
  separate unresolved case: the pinned kernel panics in `setup_IO_APIC`, while
  Rust stops at `timer-no-pin`; see `failed-type2/` and `type2-compare.txt`.

The injection scripts, raw logs, metadata, and table/MPF images are preserved
in this evidence directory and its `tools/` subdirectory.

`reference-sci-irq9/` records a separate read-only `__setup_irq` observation
for the type-1 boot.  At IRQ9 the pinned descriptor is `IO-APIC`, common state
`0x1d030000`, legacy status `0`, and both level bits clear.  Thus the C SCI
request is valid with an edge-configured descriptor; the payload must validate
the live MP trigger/polarity rather than require LEVEL unconditionally.

## Candidate history and rejected results

- Build `ee6e5e73dddf`: default constructor initially reached
  `mps-default-config` replacement, but the first boot exposed missing early
  MADT LAPIC registration.  Its log is preserved in
  `failed-type1-before-boot-apic/`.
- Build `7f397e6ff3e1`: early registration removed those warnings but exposed
  uninitialized topology shifts.  Preserved in `failed-type1-domain-shifts/`.
- Build `e2d4730f3813`: idempotent domain initialization fixed the topology
  shape; the next gate was the unimplemented MP-table ExtINT fallback.
  Preserved in `failed-type1-extint/`.
- Build `0afe395b9e31`: **input-identity rejection**.  Package-wide formatting
  had modified three unrelated APIC files.  They were restored to HEAD; the
  image is not an oracle.  See `build4-unexpected-format/`.
- Clean build `5281195adde9`: type 1 and type 5 matched the reference through
  the ExtINT warning and exact `..TIMER` line, then hit the fixed golden timer
  tuple.  The no-IRQ case still hit `mps-default-irq`.  Preserved in
  `failed-type1-timer-gate/`, `failed-type5-timer-gate/`, and
  `failed-noirq-default-irq/`.
- Build `4166476ea93e`: all three injected cases reached the SCI setup gate;
  the reference IRQ9 observation showed that edge descriptors are valid.  The
  failed logs are in `failed-*-sci-level/`.
- Clean build `8b9854b3d2bd`: MP-derived SCI trigger/polarity validation let
  type 1, type 5, no-IRQ, and the normal control all reach orderly shutdown.
- EISA review found that the pinned `CONFIG_EISA`-disabled branch warns on
  EISA bus types.  Build `735304e08aea` corrects that decoder and restores the
  reference warning for types 2, 3, and 6.

## Verified candidate

- Final build job `02bc7131d53f` verified image
  `36b3bdf0ccd399d7f3f2b955d8b4923f121ffdb2f57267ad42f9c36fd1ffa7ed`;
  `verify9.log` records successful `xtask verify`.
- `workspace9.log.gz` passed **2,242 tests**, zero failed and zero ignored;
  its header records the exact base, pin, and staged Rust blob IDs.
- `type1-compare.txt`, `type3-compare.txt`, `type4-compare.txt`,
  `type5-compare.txt`, `type6-compare.txt`, `type7-compare.txt`, and
  `noirq-compare.txt` each report `SEQUENCE_MATCH True` for the
  MPS/topology/ExtINT/timer/shutdown sequence.  The corresponding `valid-*/`
  directories preserve the Rust raw logs, injection metadata, and table images.
  `normal-control/` preserves the unmodified boot, which also shut down without
  a model panic.  `type2-compare.txt` deliberately remains a mismatch and is
  not included in the verified set.
- Final matrix job `b0ce23ba22df` passed **20/20 DIFF-PASS**, with all eight
  boots on attempt 1.  `matrix9-validation.txt`, `matrix9-input-receipt.txt`,
  and `matrix9-final/` preserve every comparison, raw log, metadata file, and
  the exact final image/input identity.

Build receipts and raw logs for the audited builds are retained alongside this
README.  A launch or a zero build exit is never treated as a boot pass.

## Remaining gates

The type-2 reference/Rust mismatch, malformed-MPC extents and other
configurations, full warning stack/register dumps, hot-add/RCU/uevent,
MSI/proc/sysfs verification, and the other active SMP obligations remain open.
No fallback-completion or full-SMP-parity claim is made.
