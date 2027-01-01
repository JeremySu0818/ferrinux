# State probe for failed job 86816112e470

- Job exit status: `1`. GDB did reach the intentional PCI panic breakpoint,
  but the launcher's expected-stop classifier did not recognize this GDB
  output form and returned a failure. This is not a passing boot or a clean
  diagnostic exit. The original receipt and raw output are preserved.
- Tested image SHA-256:
  `f045d85514af331a17f78186a0da148a8546f06f309d82984ef672edf0111c94`;
  tested ELF SHA-256:
  `2fd7f0997bb7e130ea8b39f2049458a18523bc78d0a55f22c64f930b9cdbe891`.
  Both match `probe.json` and the current files. The initramfs hash is
  `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
  No Rust/tool/test file had unstaged changes at inspection.
- Conditions and command line match the failed regular 4096 MiB boot. The
  probe used the same immutable image and shared initramfs in a disposable
  QEMU instance; it did not modify the source or image.
- `gdb.log` records only the panic-entry breakpoint hit, with caller return
  `0x10c8495`. At that point the raw state reports `ndev=0`, `fixups=0`, and
  `nprints=8`; the object dump also shows six window entries but no added PCI
  devices. The scan-return and device-count breakpoints did not print, but the
  probe instrumented only one of the compiler's two scan call paths. Therefore
  it does not yet distinguish an early pre-scan gate from a failure on the
  other path.
- The candidate serial log stops at the root-window announcements because the
  guest was stopped at panic entry. `qemu-stderr.log` and `probe.json` record
  the intentional GDB termination. Both probe scripts are included for
  reproducibility.

The next probe must cover the function entry, the early resource-tree walk,
both compiler scan call paths, and the print-ring clear. The exact failing
predicate remains open.
