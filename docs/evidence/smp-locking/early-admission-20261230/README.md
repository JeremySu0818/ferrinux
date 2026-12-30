# Early ACPI notification admission — 2026-12-30

Status: **partial unit; `smp` remains active/recheck**.  This records the
ACPICA handler-list and deferred `acpi_bus_notify` admission work, not complete
early-boot, SMP, RCU, or hotplug parity.

## Contract and counterexample

The pinned paths are:

- `drivers/acpi/acpica/evmisc.c:68-145`: select the system handler list through
  `ACPI_MAX_SYS_NOTIFY` (`0x7f`), and ignore Notify only when both the selected
  global and attached-object lists are empty.
- `drivers/acpi/bus.c:621-628`: `acpi_bus_notify` calls
  `acpi_get_acpi_dev`; a null device does not schedule hotplug and instead
  evaluates failure `_OST` (`ACPI_OST_SC_NON_SPECIFIC_FAILURE`, status 1).
- `drivers/acpi/bus.c:1441-1447`: the root system handler is installed after
  `acpi_bus_init_irq` and before the namespace scan.
- `drivers/acpi/scan.c:1931-1977` and `:2181-2247`: namespace objects are
  published before processor attachment.  `acpi_bus_post_eject` at `:361-375`
  detaches the handler but does not delete the ACPI device object, so attachment
  must survive post-eject for a later rescan.
- `drivers/acpi/osl.c:1098-1167` and `:1189-1223`: GPE, notify, and hotplug work
  are deferred through different workqueues.

The pre-fix stopped-interpreter counterexample on image `f3044d5f…` was:
reference status 1 with possible/present/online `0x7/0x7/0x7`, while Rust
emitted status `0x84`, deleted CPU1, emitted status 0, changed present/online to
`0x5`, and reached an ACPI model panic.  The raw before logs are
`before-{reference,rust}-interpreter-{qmp,serial}.log`.

The implementation now separates three states: ACPICA handler eligibility,
attached CPU ACPI-device presence, and completed GPE/notify work.  Device
attachment is refreshed when deferred notify work executes, not when AML queues
it.  CPU object publication follows the first `acpi_bus_scan` pass; post-eject
does not clear it.  Nonzero SCI/GPE counters are accepted only after dispatch
and queued work complete; incomplete work still trips the existing gates.

## Final candidate and verification

Final image: `58250b0129f57e6caa1424e0d3a1d6f80e5c4d0a7a985d16fe4bdd4461cbd838`
(`dist/ferrinux-mb1-x86_64.bin`).  Payload:
`949b3c945f9f15299456f5e0b54f425a8c4409a49a7dbacde6c7ce85ae751fab`.
Build record: `build-completion-record.json`; `xtask verify` passed.

- `workspace-completion-RUN.log.gz`: exit 0, **2,268 passed**, 387 test-result
  rows.  Its seven staged Rust entries exactly match the final index; there were
  no unstaged Rust changes.
- Final Q35 matrix job `3796b3c2e2bd`: exit 0, **20/20 DIFF-PASS**.  All eight
  boots reached the model on attempt 1, all 20 comparison files contain
  DIFF-PASS, and every metadata record names image `58250b01…`.  Raw evidence
  is under `matrix-completion/`; `matrix-completion-job.json` and
  `matrix-completion-driver.log` are preserved.
- `matrix/` (`63ae5e6a…`, job `e6ef0e1134a3`) and `matrix-deferred/`
  (`11246af2…`, job `60d4b6d8b07f`) are earlier candidates, also 20/20 but
  superseded by later admission/completion corrections.  They are retained only
  as history and are not evidence for the final image.
- `clippy-completion.log` and `clippy-head-baseline.log` have identical
  normalized diagnostic multisets (44 each; no additions).  The baseline is an
  isolated archive of HEAD `96fc6b4e…` with xtask's generated
  `build_info_gen.rs` supplied.  `acpi-acpica` Clippy is clean.

## Differential controls

The reusable stopped-marker probe is `early_admission_probe.py`.  It stops all
vCPUs before reading masks or issuing `device_del`; host polling and HMP reads
must not be allowed to move the guest across the publication boundary.

Observed on the final image and the pinned reference:

| stopped marker | reference | Rust |
|---|---|---|
| `smp: Brought up 1 node, 3 CPUs` | masks `0x7/0x7/0x7`, no removal, `/init` reached | same |
| `ACPI: Interpreter enabled` | failure `_OST` status 1, masks `0x7/0x7/0x7`, `/init` reached | same |
| `ACPI: PCI Root Bridge [PCI0]` | hot-remove `_OST` `0x84` then 0, present/online `0x5`, `/init` reached | same |

The running `repro_remove_state.py` control also matches: possible `0x7`,
present `0x7 -> 0x5 -> 0x7`, online `0x7 -> 0x5`, QMP remove/re-add events, and
both `CPU 1 is now offline` and `CPU1 has been hot-added` messages.  Raw final
logs use the `completion-` prefix.

Example commands (use a fresh `SERIAL` path for each run):

```sh
KERNEL=/home/jeremy/ferrinux/dist/ferrinux-mb1-x86_64.bin \
PAYLOAD=/home/jeremy/ferrinux/rust/target/x86_64-unknown-none/release/ferrinux-x86-64 \
INITRD=/tmp/opencode/ferrinux-smp-repro/halt-initramfs.cpio.gz \
MARKER='ACPI: Interpreter enabled' SERIAL=/tmp/opencode/early-rust.log \
python3 docs/evidence/smp-locking/early-admission-20261230/early_admission_probe.py

KERNEL=/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage \
REFERENCE=1 MARKER='ACPI: Interpreter enabled' SERIAL=/tmp/opencode/early-reference.log \
python3 docs/evidence/smp-locking/early-admission-20261230/early_admission_probe.py
```

## Remaining open gates

The original uncontrolled `early_state_masks.py` probe is **not a stable
oracle**.  On the final image, all three reference runs retained `0x7`, while
all three Rust runs removed CPU1 without a model panic.  On the preceding
`11246af2…` candidate, a host-poll-interval experiment showed the cause: Rust
retained `0x7` at `0.001s` polling but removed
at `0.05s` and `0.2s`; the reference retained masks at all three intervals but
changed from no `_OST` to failure status 1 at `0.2s`.  Thus host scheduling can
move event delivery across SCI installation and namespace publication.  The
poll logs from that preceding candidate are preserved as `poll-` files and must
not be used to claim either early parity or a semantic regression by themselves.  Full workqueue/interrupt interleaving remains open.

The stopped `Enabled 2 GPEs` boundary is likewise timing-sensitive; the
`deferred-*-gpe-*` logs from the preceding candidate are retained as diagnostics,
not as a passing control.
Device-list/local-handler notifications, actual namespace deletion and object
lifetime, general asynchronous workqueue ordering, production outgoing-CPU RCU,
netlink uevent/MODALIAS, complete online/IRQ handoff, MSI/proc/sysfs, type-2,
and other SMP/MPS/MADT gates remain open.  No full SMP, hot-add, RCU, non-Q35,
or type-2 parity is claimed.
