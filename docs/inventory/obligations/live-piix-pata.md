# Live obligation: PIIX PATA and legacy Intel boot probes

Scope: the disabled-ACPI i440FX PC path through PCI PIIX IDE registration,
PATA reset/IDENTIFY, ATAPI PACKET INQUIRY/MODE SENSE, legacy e1000 routing and
probe, and i801 ID matching. The pinned Linux revision remains
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

Verified bounded path: live PCI resources drive two PATA channels and their
legacy IRQs; real taskfile and data-port transfers identify the attached ATAPI
device and service its SCSI requests. The final PC differential reaches
`FERRINUX-INIT: done` without a model panic and includes the reference unknown
secondary-slave classification and ATAPI/SCSI/CD-ROM lines.

Open obligations:

- PIIX SATA map/SIDPR variants and non-Q35/multi-controller storage topologies
  are not implemented; they return an explicit unsupported/error boundary.
- The legacy e1000 probe implements the boot reset/RAR0/bus-report path, not
  the complete EEPROM, PHY, transmit/receive, interrupt, or reset state machines.
  Non-HWTS e1000e devices and e100 device probes remain open.
- Probe-error unwinding for partially enabled PCI/SFF state, full asynchronous
  libata ordering, and complete i801 transaction/PEC/host-notify behavior are
  not yet proven. Do not infer them from the successful boot log.
- Full RCU, netlink uevent/MODALIAS, MSI/proc/sysfs, early CPU removal, MPS
  type-2, and the other active `smp` gates remain open.

Evidence is under `docs/evidence/smp-locking/acpi-enable-disable-20261230/`.

The [PC review](../../evidence/smp-locking/review-85-20261230/README.md)
covers PIRQ selection, config error values, PIIX timings, mode revalidation
and PACKET transfer bounds. DMA execution and complete recovery remain open.
