# Current state

**Incomplete.** Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5` in
`../ferrinux-ref/linux`; active ID `smp` is `recheck` and blocks `workers`.

Earlier units remain partial; bounded evidence: `docs/evidence/`. Open: CRNG,
allocation/listener-RCU, general socket/sysfs, SO_PRIORITY credentials, exact
SO_RCVBUF/runtime sysctls/qdisc, heterogeneous AP, full RCU/IRQ/online/SMP,
MADT/type-2 IRQ0 raw-NULL mismatch, DMA/SCSI, arbitrary kernfs names, and other
SMP gates. No general socket/sysfs, randomized CRNG, full RCU/IRQ/online, or SMP
parity is claimed.

Bounded SO_DEVMEM_LINEAR/SO_DEVMEM_DMABUF (`ec0cfde1`) passed `xtask verify`,
2,406 workspace tests, live DIFF-PASS (363 bytes/side), and matrix 20/20;
evidence: `docs/evidence/smp-locking/netlink-devmem-unsupported-20261231/`.
Kobject matrix revalidated 20/20; kernfs name/lifetime storage remains open.

Large `krealloc` growth now uses checked `PageData` copies and shared owner
release. Focused 18/18, SLUB debug/release 406/406 each, workspace 2,408/2,408,
and pinned-QEMU matrix 20/20 pass on image `47ad7b04…`; evidence:
`docs/evidence/allocator-krealloc-large-20261231/`. This is model-only: no live
`krealloc` caller/differential; old-free transaction and dual-error gates remain open.

SO_RCVTIMEO/SO_SNDTIMEO negative logging lacks task comm/exec and net_ratelimit
state/jiffies/locking; probe: docs/evidence/smp-locking/timeout-producer-20261231/.
SO_PRIORITY/SO_DEBUG lack live credential/user-namespace producers. Next establish
those producers; no hard-coded log or parity is claimed.

```sh
python3 tools/tests/context.py smp drivers/acpi/acpica/exoparg2.c:365-415 rust/drivers/acpi/acpi-parse/src/exec.rs:1200-1275 rust/drivers/tty/src/serial8250_port.rs:340-395
```

Jobs: docs/engineering/job-delivery.md.
