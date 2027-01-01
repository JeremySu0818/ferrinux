# Corrected model/resource probe for job 627b02ad3e43

- Job exit status: `0`; `probe.json` records `diagnostic_expected_stop=true`.
  This is an intentional stop at the known panic, not a passing boot.
- Tested image SHA-256:
  `7f25c924372c39cc8767d63412734623fb891269c01baa0ccf6ae581f7de64da`;
  tested ELF SHA-256:
  `bcc8de49fe29a5aa600016636a61a2bb5675b14f8b8e788278ea328880594947`.
  Both match `probe.json` and the current files. The initramfs hash is
  `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
  No unstaged changes existed under `rust`, `tools`, or `tests`.
- All six devices have valid DIDs 45–50, used model records, and bus pointer
  `0x119f5d0` (`PCI_BUS_TYPE`) when read at the correct
  `F8B_MODEL + did*0x2d0 + 0x78` offset. Device-model publication is therefore
  not the failing predicate.
- The resource scan finds the expected linked MEM BAR chain: video BAR0 ->
  e1000 ROM -> e1000 BAR0 -> e1000 BAR1 -> e1000 BAR3 -> video BAR2 -> AHCI
  BAR5, all under the low MEM root window. IO BARs are linked under the IO
  windows. The root MEM windows have the expected parent and sibling links.
  Later scan matches in unrelated memory are ignored as false positives.
- The remaining failure is therefore in a later endstate field, not device
  discovery, model bus assignment, or the basic BAR claim chain. The next
  probe must inspect bus-number parentage, event deltas, and exact window
  child lists; those values were not dumped by this probe.
- Original receipt, raw serial/GDB logs, and probe scripts are preserved.
