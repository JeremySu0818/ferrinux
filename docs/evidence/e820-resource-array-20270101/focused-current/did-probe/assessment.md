# DID diagnostic probe for job 721f8cde830f

- Job exit status: `0`; `probe.json` records `diagnostic_expected_stop=true`.
  This is an intentional GDB stop at the known panic, not a passing boot.
- Tested image SHA-256:
  `7f25c924372c39cc8767d63412734623fb891269c01baa0ccf6ae581f7de64da`;
  tested ELF SHA-256:
  `bcc8de49fe29a5aa600016636a61a2bb5675b14f8b8e788278ea328880594947`.
  Both match `probe.json` and the current files. The initramfs hash is
  `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
  No unstaged changes existed under `rust`, `tools`, or `tests`.
- `gdb.log` records `DEV_ORDER [0, 1, 2, 3, 4, 5]`. Every device has
  `added=1`, header type 0, and a valid DID: slots 0–5 map to DIDs 45–50.
  The corresponding model records are used. Thus device discovery and DID
  allocation do not explain the panic.
- The first probe's bus print used `0x1293368 + did*0x2d0` as the record base
  and then added `0x78`. The disassembly shows that `used` is at record base
  `F8B_MODEL + did*0x2d0 + 0x2b8`, while `bus` is at
  `F8B_MODEL + did*0x2d0 + 0x78`. The bus values in this log are therefore
  not valid evidence. A follow-up probe must use those distinct offsets and
  also dump resource parent links; no capacity or model-publication conclusion
  is drawn from the incorrect bus print.
- The original receipt, raw serial log, GDB output, and probe scripts are
  preserved. The failed corrected boot remains open.
