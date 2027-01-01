# Endstate diagnostic probe for job 9c1235480e8b

- Job exit status: `0`; `probe.json` records `diagnostic_expected_stop=true`.
  This is an intentional stop at the known panic, not a passing boot.
- Tested image SHA-256:
  `7f25c924372c39cc8767d63412734623fb891269c01baa0ccf6ae581f7de64da`;
  tested ELF SHA-256:
  `bcc8de49fe29a5aa600016636a61a2bb5675b14f8b8e788278ea328880594947`.
  Both match `probe.json` and the current files. The initramfs hash is
  `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.
  No unstaged changes existed under `rust`, `tools`, or `tests`.
- `gdb.log` records `WINS [13, 14, 15, 16, 17, 18]`, `BUSN 19` with parent
  `0xffffffff`, and `EVENTS current=0x0 before=0x0`. Saved counts are
  `io=3 mem=13`; all six model buses were verified as `PCI_BUS_TYPE` by the
  preceding probe.
- IO window 0 has three children: `vga+` `[0x03c0-0x03df]`, ICH quirk
  `[0x0600-0x067f]`, and SMBus BAR4 `[0x0700-0x073f]`. IO window 1 has the
  two expected children. MEM window 4 has the seven expected BAR/ROM children
  in address order; windows 2, 3, and 5 are empty.
- The pinned reference census (`root-window-census/gdb.log` line 52) has the
  same `vga+` range and IO-window parent. The payload assertion at
  `main.rs:23199` incorrectly expected only the two PCI children and omitted
  the real console claim. This is the exact failing predicate; the claim and
  its ownership must be preserved, not removed or weakened.
- The original receipt, raw serial/GDB logs, and probe scripts are preserved.
  The next edit should add `vga+` to the expected ordered list and add a host
  regression that survey preserves an existing `vga+` child. Legacy IO
  producers remain a separate unmodeled parity gap.
