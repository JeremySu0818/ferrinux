# Adversarial review — overflow termination

## Scope and first observable consequences

The staged implementation has three behavior groups:

1. `rust/drivers/acpi/acpi-parse/src/fadt.rs` and `tests/parse.rs`: decode the
   FADT RESET_REG GAS and value without reading beyond the declared table.
   A wrong offset or all-or-nothing truncation changes the reset port/value or
   fabricates a register on short tables.
2. `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` boot-option parsing:
   `panic=` changes the real timeout and malformed values produce the pinned
   error. Treating these as unknown options changes both collection and the
   later termination decision.
3. The deferred panic/reset caller: `f5_check_panic_later` selects the timeout
   branch, `f5_installed_fadt` selects ACPICA's indexed FADT, and the x86 reset
   sequence performs real port and keyboard-controller fallback operations. Substituting the
   orderly debug-exit changes QEMU status and the reboot mechanism.

The production caller is `mb25_console_announce` immediately after the real
console-initcalls, matching `init/main.c:1140-1143`. The FADT descriptor was
published by the earlier F.15a table lifecycle and remains reserved/identity
mapped. No reference is retained across a subsequent mutation.

## Counterexamples and observations

- **Hard-coded `0xcf9`/`0x0f`.** The live GDB control changes only test VM
  reset metadata to `0x501`/`0x31`; both sides exit QEMU `99`. The candidate
  log shows the patched table values. This rules out the constant implementation.
- **First FACP instead of indexed FADT.** The implementation now uses
  `F15_GLOBALS.fadt_index`. The second-descriptor control in
  `live-fadt/indexed-control/` selected appended index `7` and exited QEMU
  `99`; a first-FACP implementation would have exited `0`.
- **Restart on every overflow.** `panic=0` remains a timeout on both sides and
  emits the end-of-panic line. `panic=1` delays and restarts on both sides.
- **Malformed value treated as success.** `panic=abc` and bare `panic` emit the
  same parameter error and leave the default zero timeout; both sides time out.
- **Normal debug-exit substitution.** Overflow with `panic=-1` produces runner
  `4`/QEMU `0` on both sides, unlike orderly init completion's runner `0`/QEMU
  `99`.

## Failure, ownership, and ordering review

- A short FADT is zero-filled beyond its declared extent, including partial
  GAS fields; the reset value is independently length-gated. Tests cover each
  byte boundary and the live fixture.
- A malformed `panic=` does not overwrite the last successful timeout. The
  parser handles the known parameter before `unknown_bootoption`, and the
  after-dashes pass does not retroactively apply it.
- Positive delays use the existing real delay producer with checked 64-bit
  millisecond accumulation. Negative values restart immediately; zero does not
  enter emergency restart.
- The reset path flushes printk and drains the UART before device reset. The
  15 ms ACPI delay is skipped only on the same early revision/flag returns as
  the pinned `acpi_reboot`; it follows the address-space switch otherwise.
- EFI/BIOS and non-System-IO reset-register producers are not claimed. Reaching
  an unavailable producer halts rather than reporting a fabricated reset or
  using the orderly debug-exit device.

## Evidence limits and surviving alternatives

The ten paired probes compare selected messages and termination status, not
complete boot logs. The reference panic backtrace is still absent from the
candidate, so full panic-output parity is open. System-memory/PCI reset
registers, `reboot=` mode selection, EFI/BIOS restart, and other hardware
configurations are unobserved. The full Q35 matrix passed 20/20 and the
indexed-second-FADT control passed; the remaining items above are still open.

No finding justifies closing the general auxv, NPROC, VFS, PM, registry,
krealloc, RCU/IRQ/online, or SMP obligations.
