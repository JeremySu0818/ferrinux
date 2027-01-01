# Diagnostic probe for corrected boot job ce8d52940a85

- Job exit status: `0`; `probe.json` records `diagnostic_expected_stop=true`.
  GDB intentionally stopped the guest at the known PCI panic; this is not a
  passing boot. The remote-disconnect message after the intentional `kill` is
  preserved in `gdb.log`.
- Tested image SHA-256:
  `7f25c924372c39cc8767d63412734623fb891269c01baa0ccf6ae581f7de64da`;
  tested ELF SHA-256:
  `bcc8de49fe29a5aa600016636a61a2bb5675b14f8b8e788278ea328880594947`.
  Both match `probe.json` and the current files. The initramfs hash is
  `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
  No unstaged changes existed under `rust`, `tools`, or `tests` at inspection.
- Conditions match the failed corrected regular 4096 MiB boot. The probe used
  a disposable QEMU and did not modify source or image.
- `gdb.log` records `NDEV_CHECK ndev=6 fixups=2 nprints=20` and the matching
  `FIXUP_CHECK`, so device discovery and fixup counts pass. The first device
  identity check reports slot 0, devfn 0, header type 0, and `is_added=1` (the
  probe's labels `is_added`/`hdr` were imprecise; the raw offsets are devfn,
  header type, and added flag respectively).
- At panic entry, `rax=0xffffffff`, `return=0x10c8545`, and the backtrace is in
  `mb37f_pci_enumeration_window`. This is consistent with the next DID/model
  check receiving `NONE`, but the exact device and record were not dumped by
  this first probe. A second probe must print every `dev_order` entry's DID,
  added/header fields, and corresponding model record before assigning the
  repair.
- `candidate.log` stops at the device announcements because GDB stopped at
  panic entry. The original job receipt and both probe scripts are preserved.

The failed corrected boot and this intentional diagnostic stop remain separate
visible records; no live parity claim is made.
