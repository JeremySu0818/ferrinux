# Diagnostic probe for failed job e488f09cdb11

- Job exit status: `1`; this was an intentionally stopped diagnostic, not a
  passing boot or a successful probe launcher. GDB hit the PCI panic breakpoint
  and then issued `kill`; the remote disconnected with
  `Target disconnected: ... Broken pipe`, which the launcher reported as an
  error. QEMU's receipt records `qemu_exit=0` because the GDB stub terminated
  it, not because the guest completed.
- Tested image: SHA-256
  `f045d85514af331a17f78186a0da148a8546f06f309d82984ef672edf0111c94`.
  Tested ELF: SHA-256
  `2fd7f0997bb7e130ea8b39f2049458a18523bc78d0a55f22c64f930b9cdbe891`.
  Both match `probe.json` and the current files at inspection. The initramfs
  hash is `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
- Conditions: q35, `qemu64`, 4096 MiB, 4 CPUs, the same regular command line
  and shared initramfs as job `97a405e45d44`. No source or image was changed;
  `git diff --name-only -- rust tools tests` was empty at inspection.
- GDB evidence: `gdb.log` records a hardware breakpoint hit at
  `0x10c0f30` (`panic_model_pci_enum_window`), stack return address
  `0x10c8495` in `mb37f_pci_enumeration_window`, and a backtrace through
  `mb5c_memory_accounting` and `rust_main`. Register snapshot includes
  `rcx=0x97fffffff`, `rdx=0xffffffff`, and `r12=9`; these are observations for
  the next probe, not a substitute for identifying the source branch.
- `candidate.log` stops at the root-window announcements because GDB stopped
  the guest at the panic entry before the panic function could print. It is
  therefore diagnostic evidence only. `qemu-stderr.log` records GDBstub
  termination. The original job receipt and both probe scripts are preserved.

The next diagnostic must inspect the live PCI/resource state at this breakpoint
(or use distinct, temporary diagnostics in a disposable build) to identify the
exact failed predicate. The failed boot job and this launcher failure remain
separate, visible gates.
