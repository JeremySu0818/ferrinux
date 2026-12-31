# VIA VT8237 final-fixup milestone

Final candidate image: `a31700065c08ede8d6c08f248cadb306fd236559872d9298455a69d66a7e3b50`.
The reference pin remains `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Bounded operation

The Rust PCI final-fixup table now declares vendor `0x1106`, device `0x3227`
(VIA VT8237). The dispatcher reads config byte `0x5B`; when bit `0x08` is clear,
it emits `Bypassing VIA 8237 APIC De-Assert Message` and writes the bit set.
Config-access return values are ignored, as in the pinned quirk. The wrapper's
width-specific error response is `0xff`, so a failed byte read is a no-op rather
than a spurious print/write. Both payload informational renderers are included.

This is a bounded final-fixup implementation, not a claim of general PCI,
natural-hardware, resume-early, or full-kernel parity.

## Reference evidence

The controlled ID-injected pinned boot is job `1832514e67c0` (acknowledged).
Its raw log contains:

```
pci 0000:00:1f.0: [1106:3227] type 00 class 0x060100 conventional PCI endpoint
pci 0000:00:1f.0: Bypassing VIA 8237 APIC De-Assert Message
```

The earlier write-probe jobs `35628348a7c8` and `770e0453c246` were intentional
GDB kills, not passing suites. A later attempt to preserve another write capture,
job `84419a230cad`, timed out after ID injection and did not capture the write;
its receipt, GDB output, and raw log are retained under `reference/write-probe-final/`.
It is not used as a differential result. The pinned source at `drivers/pci/quirks.c:1114-1126`
defines the read, conditional print, and `misc_control2 | 8` write used by the
Rust regression.

## Rust verification

- All 23 PCI integration tests pass in debug and release, including clear-bit
  write/print, already-set no-op, and read-error no-side-effect cases.
- `cargo fmt --check -p pci -p kernel-x86-64` passes.
- PCI Clippy passes. The payload retains its pre-existing lint warnings; no new
  PCI diagnostic was introduced.
- `xtask verify dist/ferrinux-mb1-x86_64.bin` passes, including the byte-exact
  payload round-trip recorded in `dist/build-record-pci-vt8237-20261231.json`.
- Workspace job `98dac8d4f285`: **2,501 passed, 0 failed, 0 ignored** across
  409 result groups. The original `workspace.log.gz` embeds the exact staged
  Rust diff and was checked against the current index.
- Q35 matrix job `d9da6664ff95`: **20/20 DIFF-PASS**, with all eight boots on
  attempt 1 and all completion markers present. Raw comparisons and attempts
  are under `matrix-final/`.

## Live-probe boundary and open gates

Controlled ID substitution suppresses the golden ICH LPC quirk, so the Rust
Q35 enumeration has 19 prints instead of the golden 20. Post-scan job
`2fbbdb9463a0` (an intentional-kill diagnostic) recorded `ndev=6`, bus `0`, and
`nprints=0x13`; it did not reach the final-fixup caller. No golden assertion was
bypassed to manufacture a live Rust VT8237 differential.

The VT8237 `DECLARE_PCI_FIXUP_RESUME_EARLY` path has no corresponding Rust
caller and remains open. Natural VIA hardware, other PCI variants and header
fixups, general configuration-error coverage, and all previously recorded
NPROC, initramfs, allocator, socket/sysfs, CRNG, RCU/IRQ/online, and SMP gates
remain open. Raw probe receipts and logs are under `rust-probes/`.
