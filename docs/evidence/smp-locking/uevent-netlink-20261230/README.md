# Uevent environment, netlink transport and MODALIAS — 2026-12-30

Status: **partial unit**. The active `smp` obligation remains `recheck`.
This does not claim complete userspace netlink, CPU/PCI/auxiliary MODALIAS,
RCU/IRQ/online, or type-2 parity.

## Contract and mismatch

Pinned `kobject_uevent_env` (`lib/kobject_uevent.c:476-645`) performs the
kset walk and drop legs, selects SUBSYSTEM, builds ACTION/DEVPATH/SUBSYSTEM
and caller/kset variables, applies the action switch, increments
`uevent_seqnum`, and broadcasts raw `action@devpath\0` plus NUL-terminated
environment bytes on group 1. `add_uevent_var` uses a 64-entry, 2048-byte
environment. `alloc_uevent_skb` adds no `nlmsghdr`; `netlink_broadcast`
does not add one either. UNBIND removes MODALIAS after the kset callback.

Before this unit, the Rust `KobjectTable::kobject_uevent` stopped after the
state/filter legs and explicitly recorded the environment and broadcast as
absent. A group-1 listener therefore could not observe an event. The first
live regression uses a registered platform device: the pinned fallback is
`MODALIAS=platform:<name>`, while the old path produced no payload.

The implementation keeps the existing production callers and adds the
missing operation at the kobject/kset boundary. It also wires the pinned
fourth level-2 `kobject_uevent_init` cell after `tty_class_init`, rather
than creating a socket at an arbitrary later boot window.

## Implemented legs

- Fixed inline `UeventEnv` storage with C-string/NUL semantics, bounded
  environment publication, overflow errors, path/default variables,
  caller extensions, kset name/environment callbacks, sequence numbering,
  raw payload construction, and UNBIND MODALIAS removal.
- `device_uevent_ops` filter/name/environment wiring. SUBSYSTEM comes from
  the device bus or class; DRIVER is emitted only for a registered bus with
  a bound driver. Bus callback errors propagate through the existing return
  path.
- Platform fallback `MODALIAS=platform:<name>`, present-single-HID
  `MODALIAS=acpi:<hid>:`, and the present-but-empty-companion no-fallback
  distinction. Multi-ID and OF companions are not silently truncated.
- `NETLINK_KOBJECT_UEVENT` socket state, group-1 subscriptions, owned FIFO
  listener queues, no-listener/overflow results, and the pinned ENOBUFS/
  ESRCH normalization at the kobject caller.
- Real PF_NETLINK `SocketCore::sock_register` production at the existing
  boot position; the F.12a registry gate now requires all three actual
  family registrations and their identities.

The general userspace `socket()`/`bind()`/`recvmsg()` runtime, netlink
namespaces, listener teardown, and sysfs `uevent` show/store/synthetic paths
remain separate obligations. The inline environment representation does
not claim the upstream `kzalloc` failure injection domain.

## Verified results

- Focused host suites: kobject 19 tests; drivers-base devcore 20 tests;
  net-core 17 tests. The device regression follows ADD, BIND and UNBIND on
  the same platform object and checks fallback, single-HID, empty-companion,
  DRIVER retention, and UNBIND MODALIAS removal.
- `RUN-final2.log.gz`: exit 0, **2,275 passed**. Its 21 staged Rust entries
  exactly match the final index; no unstaged Rust changes were present.
- Final image `ed25dcae454f2b46e25e5fcd94266e90a0f2103f290a35bc9b6b314cd738cdc0`;
  payload `e8be0948e89c33a534eff34b92e159d34420087ae70930929bb0a71928a2c408`.
  `xtask verify` passed; the metadata-complete 2048 MiB golden comparison
  is `DIFF-PASS` (`final2-boot.log` and `.meta`).
- Final Q35 matrix job `08788e927025`: exit 0, **20/20 DIFF-PASS**. All
  eight boots reached the model on attempt 1 with no model panic; every
  metadata record names the final image. Raw evidence is in `matrix-final2/`.
- Normalized Clippy multisets match the isolated HEAD `7e1fd73f` baseline:
  payload 44/44, kobject 0/0, drivers-base 0/0, net-core 0/0. See
  `clippy-comparison.txt` and the preserved logs.

The first candidate (`3a767c94…`) reached all nine network lines but hit
the old two-family F.12a gate (`err=0f`); the gate was corrected to the three
real registrations. The next candidate (`af61344f…`) passed a 20/20 matrix,
but a later main.rs edit made that result historical/superseded. It is
retained under `matrix-af61344f/` and is not final-candidate evidence.
The `1ad902ba…`/`2c98ff7f5010` candidate was superseded by the
blacklist-compatible conditional registry gate; its receipts remain in
`matrix-final/` and are not final-candidate evidence either.

## Remaining gates

CPU CPUID-derived MODALIAS, PCI class/ID/subsystem/slot variables and
MODALIAS, auxiliary-device production/MODALIAS, multi-ID ACPI and OF
aliases, devt/DEVTYPE/class/device-type variables, sysfs uevent reads and
synthetic events, general netlink socket syscalls/namespaces/listener
lifecycle, allocation-failure injection, initcall-blacklist variant
verification, and the existing full RCU/IRQ/online/early-timing/type-2 and
other SMP gates remain open.
