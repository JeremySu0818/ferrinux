# Adversarial review — no-MCFG device probe

## Claim and upstream contract

The patch is limited to distinguishing an absent MCFG table from a present table
with zero entries.  Pinned `pci_arch_init` performs the direct probe before MCFG
early init.  A missing table does not invoke `acpi_table_parse`; the MCFG list
stays empty and `__pci_mmcfg_init` returns before architecture mapping.  The
direct conf1 probe and `pci_direct_init` still emit the type-1 message.  A
present empty table instead takes `pci_parse_mcfg`'s `McfgNoEntries` leg.

The previous payload treated absence as fatal and could not represent that
distinction.  The new `Option<&[McfgEntry]>` API and the payload's separate
absent-MCFG renderer/end-state branches address the first divergent operation
without changing the Q35 three-print path.

## Evidence and remaining alternative

The host regression covers both `None` and `Some(&[])`, and all PCI crate tests,
workspace tests, image verification, target lint, and the Q35 matrix pass.  The
relocated-MPC `pc` probe now emits the direct type-1 line and no ECAM records on
both kernels.

The strongest surviving alternative is not another MCFG shape: it is the later
ACPI enable failure.  The reference reports that failure, disables ACPI, and
continues; Rust stops at `acpi events enable-fail out of model 0x2`.  That is a
separate disabled-lineage operation and is not solved or hidden by this patch.
Full `pc` parity therefore remains open, and no ACPI-disabled state, later log,
or completion is fabricated.
