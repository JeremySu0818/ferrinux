# Conf2 VM probe — out of model

The `pci=conf2` experiment did not reach `pci_setup_device` on either side and is
not used as differential or parity evidence.

- The pinned reference logged `PCI: Fatal: No config space access function found`
  and `PCI: System does not support PCI`, then reached `/init` and orderly
  shutdown.
- The pre-fix Rust image stopped at the existing
  `FERRINUX-PANIC-MODEL: device-probe window out of model` gate and timed out.

The raw logs and metadata are preserved here to document that boundary. The
source-derived `pci_setup_device` regression and the normal Q35 matrix are the
relevant evidence for this unit.
