# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

NPROC `c0304329…` adds flag-aware memblock reservations, a brk arena/used-extent
reservation, pre-ACPI snapshot, and bounded `getrlimit`; `xtask verify`,
workspace 2478 (job `5d90d795388a`), and Q35 20/20 (job `0348e1744672`) pass.
Exact probe remains DIFF-FAIL: reference 7881 versus Rust 8030; reservation
geometry is unresolved. Runtime mutation `ef69b96b…` adds current/max pairs
and current-init `setrlimit`/`prlimit64`; workspace `68fa78cc773b` passed 2,483
and Q35 `c8f86ca41c01` passed 20/20. All 31 post-initial transition lines match;
the initial geometry DIFF-FAIL remains open. Evidence:
`docs/evidence/smp-locking/nproc-order-final-20261231/` and
`docs/evidence/smp-locking/nproc-mutation-20261231/`.

PCI/initrd `adc4d57a…`; VT8237 `a3170006…`; gzip `969eb871…`
(workspace `98dac8d4f285` 2,501 / `15c409668482` 2,498;
Q35 `d9da6664ff95` / `619c13ac267e` 20/20).
VT8237 live/RESUME_EARLY open.
Credentials/routes: setregid `bc6feb26…`, setreuid `13776c26…`,
route/deferred `5b36a0fb…`, RAR0 `49681702…`. Open: user namespaces,
runtime NPROC/sysctl, route-cache, CRNG, RCU/IRQ/online/SMP, socket/sysfs,
kobject lifetime (early-allocator blocked)/names, dynamic SLUB, `krealloc`,
and initramfs hardlink, truncation, decompression, and no-init paths.
No general socket/sysfs/CRNG/SMP parity is claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
