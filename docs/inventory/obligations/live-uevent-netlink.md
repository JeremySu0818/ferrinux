# Production uevent environment and MODALIAS transport

Status: partially addressed; the active `smp` obligation remains **recheck**.

The live kobject path now builds the pinned environment and raw
`action@devpath\0` payload, including default and kset-specific variables,
sequence numbering, UNBIND MODALIAS removal, and an optional netlink
broadcast transport. Device subsystem/DRIVER selection and platform
fallback/single-HID ACPI MODALIAS are connected through real device ADD,
BIND and UNBIND callers. NETLINK_KOBJECT_UEVENT socket state, group-1
listener queues, and the fourth postcore `kobject_uevent_init` cell are
present; PF_NETLINK registration uses the real SocketCore producer.

The earlier platform/PCI unit remains verified on image `ed25dcae…` (workspace
2,275 tests and matrix `08788e927025` 20/20); its evidence is under
`docs/evidence/smp-locking/uevent-netlink-20261230/`.

The current CPU candidate adds a reusable `x86-cpuid` producer: raw CPUID
words, scattered and speculation features, dependency clearing, forced masks,
AMD family-0x0f canonicalization, and SMP common-mask reduction. Other
vendor/family `c_init` paths return `Unsupported` rather than emitting a
partial bitmap. Image `81eb4fac…` passes `xtask verify`; `RUN-final.log`
passes 2,286 tests and final Q35 matrix `7a43df6fd1d3` passes 20/20. Six
final-image production `cpu_uevent` callbacks (three ADD and three BIND) match
the reference MODALIAS bytes; the BINDs also contain `DRIVER=processor`. Raw
callback dumps and the comparison are in
`docs/evidence/smp-locking/cpu-capability-20261230/uevent/final3/`.

The bounded userspace uevent netlink subset is also implemented: ring-3
close/socket/bind/sendmsg/recvmsg routing, AF_NETLINK protocol-15 raw/dgram
socket creation, group binding, one-iovec kernel-port-0 requests, queued
receive/truncation, and close cleanup. Image `e9b2d995…` passes 2,292 workspace
tests, `xtask verify`, and a 20/20 Q35 matrix. A two-message live differential
matches after normalizing only the absolute SEQNUM offset; each side increments
it by one. Evidence is in `docs/evidence/smp-locking/netlink-uevent-20261230/`.

The 2026-12-31 scattered-send candidate extends that bounded path to validated
multi-iovec requests to kernel port 0, including headers and ACK echoes split
across segments and enforces the default send-buffer limit. Image `a2bce43f…`
passes `xtask verify`; workspace job `a167d66d4f64` passes 2,337 tests, the
enhanced live differential matches normalized payloads, importer errors and
both threshold outcomes, and matrix job `2b64e08d27d3` passes 20/20. Evidence
is in `docs/evidence/smp-locking/netlink-scatter-20261231/`.

The scattered-receive follow-up shares the importer, adds safe sink copies and
preserves access_ok versus mapped-copy fault ordering. Image `14180c09…`
passes `xtask verify`; workspace job `04e9fa62bc1a` passes 2,341 tests, normal,
overflow and copy-fault differentials are `DIFF-PASS`, and matrix job
`3ba714bf1de7` passes 20/20. Evidence is in
`docs/evidence/smp-locking/netlink-recv-20261231/`.

The explicit-unicast follow-up preserves raw user datagrams and sender port IDs
within the bounded inline queue. Image `d0ad8610…` passes `xtask verify`;
workspace job `3966be292cdc` passes 2,343 tests, the exact 49-byte live
payload comparison is `DIFF-PASS`, and matrix job `01a810268fea` passes 20/20.
Evidence is in `docs/evidence/smp-locking/netlink-unicast-20261231/`.

The group-1 multicast follow-up adds sender/destination exclusion and preserves
the unicast or kernel-input leg. Image `60d65248…` passes `xtask verify`;
workspace job `64c84a69230e` passes 2,344 tests, both raw payload comparisons
are `DIFF-PASS`, and matrix job `cc11dfcd6b9f` passes 20/20 with one permitted
PIT retry. Evidence is in `docs/evidence/smp-locking/netlink-multicast-20261231/`.
The connected-socket follow-up adds saved destination state, syscall-42 routing,
null-name destination lookup, disconnect reset, and connected-peer checks. Image
`4e04cdeb…` passes `xtask verify`; workspace job `db292407d131` passes 2,346
tests, null-name/peer/disconnect differentials are `DIFF-PASS`, and matrix job
`6e200fd9152b` passes 20/20. Evidence is in
`docs/evidence/smp-locking/netlink-connect-20261231/`. The group-mask follow-up preserves the 32-bit bind mask and `ffs`
source group metadata for unicast, multicast, combined masks, and connected
destinations. Image `9c674eff…` passes `xtask verify`; workspace job
`cb88cf35274c` passes 2,349 tests, and group-2/combined-mask live comparisons
are `DIFF-PASS`. Evidence is in `docs/evidence/smp-locking/netlink-groups-20261231/`;
matrix job `e7c76be79183` passed 20/20 (reg512 required one permitted PIT
retry). The bounded autobind follow-up retries unique negative port IDs with
safe wraparound and normalizes invalid public rover state; image `853d27db…`
passes `xtask verify`, workspace job `8edcbd94ca62` passes 2,354 tests, and
live autobind/unicast is `DIFF-PASS`; matrix job `52bdd7b3213e` passes 20/20.
Randomized autobind CRNG parity remains open. The earlier inline-only
large-datagram limitation is superseded by the owned-storage unit below;
large-allocation fallback and listener lifecycle gates remain open.

The getname follow-up adds syscall 51/52 routing and the pinned local/peer
address and `move_addr_to_user` length semantics. Image `f2b49b01…` passes
`xtask verify`; workspace job `7bb66eb50504` passes 2,355 tests; the complete
getname transcript and autobind unique-negative-port-ID comparison are
`DIFF-PASS`; matrix job `a92caa618e22` passes 20/20. Evidence is in
`docs/evidence/smp-locking/netlink-getname-20261231/`.

The precedence-fixed membership/group-mask repair preserves all 32 bind bits and adds add/drop
membership with group-2 multicast. Image `1972f48b…` passes `xtask verify`;
workspace job `86c9ef6810da` passes 2,357 tests; the complete membership
transcript and prior autobind/getname controls are `DIFF-PASS`; matrix job
`67d7ccbd1d13` passes 20/20. This corrects the earlier unknown-group-clearing
interpretation. Evidence is in
`docs/evidence/smp-locking/netlink-membership-20261231/`.

The sendto follow-up adds syscall 44 single-buffer routing with `import_ubuf`
and `move_addr_to_kernel` semantics. Image `9514a3e1…` passes `xtask verify`;
workspace job `e46c05f61ce2` passes 2,357 tests; the complete sendto transcript
and prior autobind/getname/membership controls are `DIFF-PASS`; matrix job
`001263f9a8be` passes 20/20. Evidence is in
`docs/evidence/smp-locking/netlink-sendto-20261231/`.

The recvfrom follow-up adds syscall 45 single-buffer receive with optional
source-address copying through the shared `move_addr_to_user` helper. Image
`87c0f74f…` passes `xtask verify`; workspace job `1e2db4c1965f` passes 2,357
tests; the complete recvfrom transcript and prior sendto/getname/autobind/
membership controls are `DIFF-PASS`; matrix job `f53b594e939f` passes 20/20.
Evidence is in `docs/evidence/smp-locking/netlink-recvfrom-20261231/`.

The owned-large-datagram follow-up keeps small messages inline and adds fallible,
reference-counted owned storage for larger messages, with one allocate/copy before
multicast, unicast, kernel input, and ACK handling. Image `2c624772…` passes
`xtask verify`; workspace job `059ba5188b8e` passes 2,359 tests with no failures
or ignored cases; the exact 4,096-byte live differential is `DIFF-PASS`; matrix
job `c69009b5ee06` passes 20/20 with one attempt per boot. Evidence is in
`docs/evidence/smp-locking/netlink-large-20261231/`. This does not close
allocation-failure injection, vmalloc fallback, full skb/congestion behavior, or
listener RCU lifecycle.

The `SO_ERROR` follow-up adds syscall 55 and takes/clears the listener's pending
error with pinned length and copy-fault ordering. Image `98483bb2…` passes
`xtask verify`; final workspace job `69e7e6f55ce5` passes 2,360 tests with no
failures or ignored cases; the normalized live differential is `DIFF-PASS`;
matrix job `bffc70f3cc82` passes 20/20. Evidence is in
`docs/evidence/smp-locking/netlink-so-error-20261231/`. Other socket options,
sysfs, allocation-failure injection, and listener RCU lifecycle remain open.

The socket identity follow-up adds `SO_TYPE`, `SO_PROTOCOL`, and `SO_DOMAIN`
reads from the existing netlink socket record through the same getsockopt copy
path. Image `ee387f96…` passes `xtask verify`; workspace job `c4aaee39248e`
passes 2,361 tests with no failures or ignored cases; the combined normalized
live differential is `DIFF-PASS`; matrix job `ec56035ba1ea` passes 20/20.
Evidence is in `docs/evidence/smp-locking/netlink-socket-identity-20261231/`.
Other socket options, sysfs, allocation-failure injection, and listener RCU
lifecycle remain open.

The `SO_OOBINLINE` follow-up adds a per-socket boolean with normalized set/get
transitions through the shared getsockopt and setsockopt paths. Image `a148343b…`
passes `xtask verify`; workspace job `013cebb067ba` passes 2,362 tests with no
failures or ignored cases; the combined normalized live differential is
`DIFF-PASS`. Matrix job `195211bff77d` passed 20/20 with one attempt per boot.
Evidence is in
`docs/evidence/smp-locking/netlink-oob-20261231/`. Other socket options, sysfs,
allocation-failure injection, and listener RCU lifecycle remain open.

The reuse-option follow-up adds per-socket `SO_REUSEADDR` state and the pinned
non-INET `SO_REUSEPORT` rejection, with a collision control showing that
`SO_REUSEADDR` does not change netlink port-ID insertion. Image `e9a1bcbf…`
passes `xtask verify`; workspace job `cecec6e0a600` passes 2,364 tests with no
failures or ignored cases; the combined normalized live differential is
`DIFF-PASS`; matrix job `fff59ded782b` passed 20/20 with one attempt per boot.
Evidence is in `docs/evidence/smp-locking/netlink-reuse-20261231/`. Other socket
options, sysfs, allocation-failure injection, and listener RCU lifecycle remain
open.

The `SO_LINGER` follow-up adds the pinned 8-byte record, per-socket flag and
jiffy timeout, unsigned timeout conversion/clamping, disable persistence, and
variable-length getsockopt prefix copies. Image `8d2d772f…` passes `xtask
verify`; workspace job `31d2e6876cd6` passes 2,365 tests with no failures or
ignored cases; the complete normalized live differential is `DIFF-PASS` at
3,384 bytes per side; matrix job `742887b264d2` passed 20/20 with one attempt
per boot. Evidence is in `docs/evidence/smp-locking/netlink-linger-20261231/`.
Other socket options, sysfs, allocation-failure injection, and listener RCU
lifecycle remain open.

The boolean-flags follow-up adds independent `SO_BROADCAST` and `SO_KEEPALIVE`
state with the pinned four-byte `valbool` normalization and shared get/set copy
ordering. Image `5dee9e12…` passes `xtask verify`; workspace job `6e02d516a637`
passes 2,368 tests with no failures or ignored cases; the complete normalized
live differential is `DIFF-PASS` at 4,578 bytes per side. Matrix job
`5d102f025210` passed 20/20 with one attempt per boot. These are state-only
claims: netlink broadcast
delivery and keepalive timer behavior remain open.

The low-water-mark follow-up adds `SO_RCVLOWAT` state with the pinned negative
to `INT_MAX` and zero to `1` normalization, plus constant `SO_SNDLOWAT` reads
and `ENOPROTOOPT` set rejection. Image `8b11561b…` passes `xtask verify`; the
complete normalized live differential is `DIFF-PASS` at 5,413 bytes per side.
Workspace job `a539dc2b28cd` passed 2,369 tests with no failures or ignored
cases. Matrix job `212266cf25e7` passed 20/20 with one attempt per boot.
Receive-queue
capacity and send-queue behavior remain outside this bounded claim.

The misc-flags follow-up adds independent `SO_DONTROUTE` and `SO_NO_CHECK`
state with the pinned four-byte `valbool` normalization and shared get/set copy
ordering. Image `bfa97c4e…` passes `xtask verify`; workspace job `a97f19b050c5`
passes 2,370 tests with no failures or ignored cases; the complete normalized
live differential is `DIFF-PASS` at 6,583 bytes per side. Matrix job
`26bcea1521e5` passed 20/20 with one attempt per boot. The pinned `SO_DONTROUTE` branch also calls
`sk_dst_reset`; no netlink destination-cache producer was found in the pinned
netlink path, and route-cache behavior for other families remains open.

The `SO_BSDCOMPAT` follow-up implements the pinned empty set branch and zeroed
four-byte get result through the shared socket-option adapter. Image
`4cb3ab42…` passes `xtask verify`; fresh workspace job `c8f9f6e4c499` passes
2,371 tests with no failures or ignored cases; the complete normalized live
differential is `DIFF-PASS` at 7,444 bytes per side. Corrected matrix job
`83f4d0b70d31` passed 20/20 with one attempt per boot. No persistent socket state or privilege rule was
added. Evidence: `docs/evidence/smp-locking/netlink-bsdcompat-20261231/`.

The `SO_SNDBUF` follow-up adds per-socket `sk_sndbuf`/`sk_userlocks` state,
pinned initial-`wmem_max` normalization, and the live per-socket send-limit
check. Image `34318890…` passes `xtask verify`; the complete normalized live
differential is `DIFF-PASS` at 8,661 bytes per side, including the small-buffer
`EMSGSIZE` and raised-buffer successful receive controls. Workspace job
`19db0c771fe4` passed 2,372 tests with no failures or ignored cases; matrix job
`0de21b121ea6` passed 20/20 with one attempt per boot. Runtime netns
`wmem_max`/`wmem_default` mutation, write-space wakeup behavior, `SO_RCVBUF`,
force variants, and general socket/SMP gates remain open. Evidence:
`docs/evidence/smp-locking/netlink-sndbuf-20261231/`.

The `SO_PEEK_OFF` follow-up implements the pinned netlink `EOPNOTSUPP` result
for both generic operations and preserves four-byte set-import, short-input,
bad-pointer, and failed-get copy ordering. Image `1bd6a53d…` passes `xtask
verify`; the complete normalized live differential is `DIFF-PASS` at 9,208 bytes
per side. Workspace job `d4a607dd6e04` passed 2,373 tests with no failures or
ignored cases; matrix job `e5544969a4a4` passed 20/20 with one attempt per boot.
Peek-offset support for
families with a real callback and general
socket/SMP gates remain open. Evidence:
`docs/evidence/smp-locking/netlink-peekoff-20261231/`.

The `SO_ACCEPTCONN` follow-up adds the pinned socket state field, initialized to
`TCP_CLOSE`, and evaluates `SO_ACCEPTCONN` against `TCP_LISTEN`; sets retain the
generic `ENOPROTOOPT` fallthrough after common import. Image `da9837e9…` passes
`xtask verify`; the complete normalized live differential is `DIFF-PASS` at
9,555 bytes per side. Workspace job `6a35b8822854` passed 2,374 tests with no
failures or ignored cases; matrix job `2896e210b31c` passed 20/20 with one
attempt per boot. A real listen/accept path and general socket/SMP gates
remain open. Evidence: `docs/evidence/smp-locking/netlink-acceptconn-20261231/`.

The SCM follow-up adds `SO_PASSCRED` boolean state with pinned `valbool`
normalization and returns `EOPNOTSUPP` for `SO_PASSPIDFD`/`SO_PASSRIGHTS`, which
require AF_UNIX. Image `4eec840a…` passes `xtask verify`; the complete normalized
live differential is `DIFF-PASS` at 10,575 bytes per side. Workspace job
`772fca25463f` passed 2,375 tests with no failures or ignored cases; matrix job
`11f772e37c5c` passed 20/20 with one attempt per boot. Ancillary
`SCM_CREDENTIALS` delivery, AF_UNIX pidfd/rights support, and general socket/SMP
gates remain open. Evidence: `docs/evidence/smp-locking/netlink-scm-20261231/`.

The `SO_MAX_PACING_RATE` follow-up adds per-socket rate/status state, the pinned
64-bit set import, and length-dependent 64-bit or clamped 32-bit gets. Image
`a569237f…` passes `xtask verify`; the complete normalized live differential is
`DIFF-PASS` at 11,728 bytes per side. Workspace job `553a8da3ff73` passed 2,376
tests with no failures or ignored cases; matrix job `7c10e20a2ad8` passed 20/20 with one attempt per boot.
qdisc/FQ packet scheduling and general
socket/SMP gates remain open. Evidence:
`docs/evidence/smp-locking/netlink-pacing-20261231/`.

The `NETLINK_LIST_MEMBERSHIPS` follow-up adds the socket's `ngroups` state and
the pinned one-word list snapshot, including zero-group versus allocated state,
short-buffer copies, required-length write-back after data faults, and
failure-side publication on invalid membership or bind. Image `60712cfb…`
passes `xtask verify`; workspace job `b7c764bf7265` passed 2,378 tests with no
failures or ignored cases, and the complete live differential is `DIFF-PASS` at
794 bytes per side. Evidence:
`docs/evidence/smp-locking/netlink-list-20261231/`. Matrix job `a66b159e2fa0`
passed 20/20 DIFF-PASS with one permitted `flag512` PIT retry.

The `NETLINK_CAP_ACK` follow-up adds per-socket boolean state/get normalization
and error-ACK capping with `NLM_F_CAPPED`, including short-length and data-fault
write-back behavior. Image `dac90fee…` passes `xtask verify`; workspace job
`2842cb2b5763` passed 2,380 tests with no failures or ignored cases, and the
complete live differential is `DIFF-PASS` at 811 bytes per side. Evidence:
`docs/evidence/smp-locking/netlink-cap-ack-20261231/`. Matrix job `4e84855d8fe0`
passed 20/20 DIFF-PASS with no retries. EXT_ACK TLVs and the other gates remain
open.

The bounded `NETLINK_EXT_ACK` follow-up adds per-socket EXT_ACK state and the
pinned oversized-uevent `uevent message too big` TLV, including CAP_ACK
interaction and non-aligned request padding. Image `ab13d11c…` passes
`xtask verify`; workspace job `8d10d3495ad8` passed 2,382 tests with no failures
or ignored cases, and the complete four-scenario differential is `DIFF-PASS` at
1,517 bytes per side. Matrix job `c6f42b59dc15` passed 20/20 with no retries.
Evidence: `docs/evidence/smp-locking/netlink-ext-ack-20261231/`. Other extended-
error producers and the other gates remain open.

The bounded `NETLINK_NO_ENOBUFS` follow-up adds per-socket flag state and the
pinned first-transition queue-overflow error/congestion rules through the
existing listener caller. Image `ba341b4c…` passes `xtask verify`; final
workspace job `b9b547831906` passed 2,387 tests with no failures or ignored
cases, and the complete live differential is `DIFF-PASS` at 1,617 bytes per
side. Matrix rerun `99097cc7f767` passed 20/20 (one `reg256` PIT retry);
the first failure is archived. The fixed
listener queue is not exact `sk_rcvbuf`/truesize accounting; general unicast
and ACK overflow, broadcast-send-error returns, blocking waits, and the other
gates remain open. Evidence:
`docs/evidence/smp-locking/netlink-no-enobufs-20261231/`.

The bounded `SO_RXQ_OVFL` follow-up adds per-socket boolean state and generic
set/get routing with pinned `valbool`, short-length, and fault behavior. Image
`933c6534…` passes `xtask verify`; workspace job `c31e78546d28` and a full
release workspace run each passed 2,388 tests, and the complete live differential
is `DIFF-PASS` at 542 bytes per side. Matrix rerun `cf888395b975` passed 20/20 with no retries; the first failure is
archived. Overflow ancillary delivery and the other gates remain open.
Evidence: `docs/evidence/smp-locking/netlink-rxq-ovfl-20261231/`.

The bounded `SO_WIFI_STATUS` follow-up adds per-socket boolean state and generic
set/get routing with pinned `valbool`, short-length, and fault behavior.
Workspace job `1dfbb1532c1e` passed 2,389 tests with no failures or ignored
cases; the preserved pre-change differential is intentionally `DIFF-FAIL`.
Image `6dcd4c1d…` passes `xtask verify`; a full release workspace run also passed
2,389 tests, and the complete live differential is `DIFF-PASS` at 548 bytes per
side. Matrix job `a8529499c8d5` passed 20/20 with no retries. WiFi-status
ancillary delivery and the other gates remain open.
Evidence: `docs/evidence/smp-locking/netlink-wifi-status-20261231/`.

The bounded `SO_NOFCS` follow-up adds per-socket boolean state and generic
set/get routing with pinned `valbool`, short-length, and fault behavior.
Workspace job `7c643b17e8cc` passed 2,390 tests with no failures or ignored
cases; the preserved pre-change differential is intentionally `DIFF-FAIL`.
Image `305fe2c0…` passes `xtask verify`; a full release workspace run also passed
2,390 tests, and the complete live differential is `DIFF-PASS` at 536 bytes per
side. Matrix job `00c495a58677` passed 20/20 with no retries. FCS behavior and
the other gates remain open.
Evidence: `docs/evidence/smp-locking/netlink-nofcs-20261231/`.

The bounded `SO_RCVMARK` follow-up adds per-socket boolean state and generic
set/get routing with pinned `valbool`, short-length, and fault behavior.
Workspace job `b4b712f89b37` passed 2,391 tests with no failures or ignored
cases; the preserved pre-change differential is intentionally `DIFF-FAIL`.
Image `328130197e53…` passes `xtask verify`; the complete live differential
is `DIFF-PASS` at 540 bytes per side. Matrix job `3f48ba6866e6` passed 20/20
with no retries. Mark behavior and the other gates remain open.
Evidence: `docs/evidence/smp-locking/netlink-rcvmark-20261231/`.

The bounded `SO_RCVPRIORITY` follow-up adds per-socket boolean state and generic
set/get routing with pinned `valbool`, short-length, and fault behavior.
Focused net-core tests pass 67/67 in debug and release; workspace job
`d15e78036587` passed 2,392 tests with no failures or ignored cases. The
preserved pre-change differential is intentionally `DIFF-FAIL`. Image
`a9e4fa9c…` passes `xtask verify`; the complete live differential is
`DIFF-PASS` at 548 bytes per side. Matrix job `6273ee71f5d8` passed 20/20 with
no retries. The AF_NETLINK priority/CMSG probe passes with RECV_LEN=0 and no CMSG on both sides; generic ancillary priority delivery for other protocol families remains open. See `docs/evidence/smp-locking/priority-cmsg-20270101/` and `docs/evidence/smp-locking/rcvpriority-current-20270101/`.
Evidence: `docs/evidence/smp-locking/netlink-rcvpriority-20261231/`.

The bounded `SO_BUF_LOCK` follow-up updates the existing `userlocks` bitmask
with the pinned two-bit mask and generic set/get routing. Focused net-core tests
pass 68/68 in debug and release; workspace job `a581ed44b2c2` passed 2,393 tests
with no failures or ignored cases. The preserved pre-change differential is
intentionally `DIFF-FAIL`. Image `f5ff05fa…` passes `xtask verify`; the complete
live differential is `DIFF-PASS` at 980 bytes per side. Matrix job
`8e66facea7db` passed 20/20 with no retries. Buffer-lock enforcement, other
`sk_userlocks` producers, and protocol-specific lock bits remain open, along
with the other gates.
Evidence: `docs/evidence/smp-locking/netlink-buflock-20261231/`.

The bounded `SO_LOCK_FILTER` follow-up adds per-socket flag state and the
pinned locked-transition `EPERM` rule with generic set/get routing. Focused
net-core tests pass 69/69 in debug and release; workspace job `ea9d47043646`
passed 2,394 tests with no failures or ignored cases. The preserved pre-change
differential is intentionally `DIFF-FAIL`. Image `d6105e25…` passes
`xtask verify`; the complete live differential is `DIFF-PASS` at 666 bytes per
side. Matrix job `0173c4e45e68` passed 20/20 with no retries. Filter attachment,
detachment, and their locking effects remain open.
Evidence: `docs/evidence/smp-locking/netlink-lockfilter-20261231/`.

The bounded `SO_SELECT_ERR_QUEUE` follow-up adds per-socket flag state and
generic set/get routing with pinned `valbool`, short-length, and fault behavior.
Focused net-core tests pass 70/70 in debug and release; workspace job
`b84a22c6e999` passed 2,395 tests with no failures or ignored cases. The
preserved pre-change differential is intentionally `DIFF-FAIL`. Image
`464faadbc259…` passes `xtask verify`; the complete live differential is
`DIFF-PASS` at 619 bytes per side. Matrix job `51c2c3136872` passed 20/20 with
no retries. Error-queue selection, delivery, and `EPOLLPRI` behavior remain open,
along with the other gates.
Evidence: `docs/evidence/smp-locking/netlink-selecterr-20261231/`.

The bounded `SO_TIMESTAMP`/`SO_TIMESTAMPNS` follow-up adds four old/new
per-socket flag states and generic set/get routing with the pinned helper and
get predicates, short-length, and fault behavior. Focused net-core tests pass
71/71 in debug and release; workspace job `cf895a73034c` passed 2,396 tests with
no failures or ignored cases. The preserved pre-change differential is
intentionally `DIFF-FAIL`. Image `644de867ac90…` passes `xtask verify`; the
complete live differential is `DIFF-PASS` at 4,281 bytes per side. Matrix job
`ac64910687cc` passed 20/20 with no retries. Global timestamp enablement,
`SO_TIMESTAMPING` records and PHC binding, timestamp generation, and ancillary
delivery remain open, along with the other gates.
Evidence: `docs/evidence/smp-locking/netlink-timestamps-20261231/`.

The bounded `SO_INCOMING_CPU` follow-up adds signed per-socket state and
generic set/get routing with the pinned no-callback direct store and default.
Focused net-core tests pass 72/72 in debug and release; workspace job
`f2a57df3f18e` passed 2,397 tests with no failures or ignored cases. The
preserved pre-change differential is intentionally `DIFF-FAIL`. Image
`8d1c201e3997…` passes `xtask verify`; the complete live differential is
`DIFF-PASS` at 658 bytes per side. Matrix job `f6aee4098b02` passed 20/20 with
no retries. Reuseport accounting and CPU selection/scheduling for families with
a reuseport callback remain open, along with the other gates.
Evidence: `docs/evidence/smp-locking/netlink-incoming-cpu-20261231/`.

The bounded `SO_PEERNAME` follow-up adds the peer-address result and dedicated
getsockopt routing with the pinned 12-byte length limit and fault ordering.
Focused net-core tests pass 73/73 in debug and release; workspace job
`1f6116e446a0` passed 2,398 tests with no failures or ignored cases. The
preserved pre-change differential is intentionally `DIFF-FAIL`. Image
`954f61fede7f…` passes `xtask verify`; the complete live differential is
`DIFF-PASS` at 648 bytes per side. Matrix job `56042293decb` passed 20/20 with
no retries. LSM/security hooks, other socket families, and general socket
behavior remain open, along with the other gates.
Evidence: `docs/evidence/smp-locking/netlink-peername-20261231/`.

The bounded `SO_ZEROCOPY`/`SO_TXREHASH` follow-up adds the pinned AF_NETLINK
unsupported-family get/set results and common option-import routing. Focused
net-core tests pass 74/74 in debug and release; the workspace exercise passed
2,399 tests with no failures or ignored cases. Image `fc4f89599c17…` passes
`xtask verify`; the complete live differential is `DIFF-PASS` at 1,207 bytes
per side, and the pinned-QEMU matrix passed 20/20 with no retries. The
original incorrect `T_BAD_GET` expectation is retained beside the corrected
`-95` derivation. Real zerocopy, TCP retransmit, other socket families, and
the other gates remain open.
Evidence: `docs/evidence/smp-locking/netlink-unsupported-options-20261231/`.

The bounded `SO_RESERVE_MEM` follow-up adds the pinned AF_NETLINK
unsupported-family get/set results and common option-import routing. Focused
net-core tests pass 75/75 in debug and release; the workspace exercise passed
2,400 tests with no failures or ignored cases. Image `0357d5024905…` passes
`xtask verify`; the complete live differential is `DIFF-PASS` at 841 bytes
per side, and the pinned-QEMU matrix passed 20/20 with no retries. Real
reserved-memory accounting, memcg charging, page rounding, and TCP behavior
remain open.
Evidence: `docs/evidence/smp-locking/netlink-reserve-mem-20261231/`.

The bounded `SO_PASSSEC` follow-up adds the per-socket `sk_scm_security`
boolean and pinned `valbool` get/set routing. Focused net-core tests pass
76/76 in debug and release; the workspace exercise passed 2,401 tests with no
failures or ignored cases. Image `a47feb46f45b…` passes `xtask verify`; the
complete live differential is `DIFF-PASS` at 704 bytes per side, and the
pinned-QEMU matrix passed 20/20 with no retries. LSM/security hooks and
SCM_SECURITY ancillary delivery remain open.
Evidence: `docs/evidence/smp-locking/netlink-passsec-20261231/`.

The bounded `SO_BUSY_POLL` follow-up adds the per-socket `sk_ll_usec` value
and pinned nonnegative get/set routing. Focused net-core tests pass 77/77 in
debug and release; the workspace exercise passed 2,402 tests with no failures
or ignored cases. Image `3299b40abb97…` passes `xtask verify`; the complete
live differential is `DIFF-PASS` at 840 bytes per side, and the pinned-QEMU
matrix passed 20/20 with no retries. Runtime netns sysctl mutation and actual
busy-poll scheduling remain open. The bounded `SO_PREFER_BUSY_POLL` and
`SO_BUSY_POLL_BUDGET` option-state/capability implementation is verified on
image `4a7971d3…`; evidence: `docs/evidence/smp-locking/netlink-busy-poll-options-20261231/`.
Evidence: `docs/evidence/smp-locking/netlink-busypoll-20261231/`.

The bounded `SO_MARK` follow-up adds the per-socket u32 mark and namespace
`CAP_NET_RAW`/`CAP_NET_ADMIN` checks verified on image `260f0091…`; evidence:
`docs/evidence/smp-locking/netlink-mark-20261231/`. AF_NETLINK's saved
`dst_portid`/`dst_group` are preserved; generic `sk_dst_cache`/TX-queue reset
parity remains open.

The bounded `SO_SNDBUFFORCE` follow-up adds the capability-checked force
normalization verified on image `4a4b7392…`; evidence:
`docs/evidence/smp-locking/netlink-sndbuf-force-20261231/`. Its `goto set_sndbuf`
path skips the ordinary wmem_max clamp; sender wakeup/scheduling and
`SO_RCVBUFFORCE` receive-buffer accounting remain open.

The bounded `SO_CNX_ADVICE` follow-up adds the pinned AF_NETLINK no-op set
routing. The source-derived zero-initialized txhash/destination-cache proof
and neighboring busy-poll control are preserved. Focused net-core tests pass
78/78 in debug and release; the workspace exercise passed 2,403 tests with no
failures or ignored cases. Image `ed3bd4be3599…` passes `xtask verify`; the
complete live differential is `DIFF-PASS` at 343 bytes per side, and the
pinned-QEMU matrix passed 20/20 with no retries. Route-cache and txhash
behavior for other families remain open.
Evidence: `docs/evidence/smp-locking/netlink-cnx-advice-20261231/`.

The bounded `SO_DEVMEM_DONTNEED` follow-up adds the pinned AF_NETLINK
non-TCP `EBADF` result and common import ordering. Focused net-core tests pass
79/79 in debug and release; the workspace exercise passed 2,404 tests with no
failures or ignored cases. Image `5fb467368cf8…` passes `xtask verify`; the
complete live differential is `DIFF-PASS` at 285 bytes per side, and the
pinned-QEMU matrix passed 20/20 with no retries. TCP token allocation, dmabuf
fragment processing, and other socket families remain open.
Evidence: `docs/evidence/smp-locking/netlink-devmem-dontneed-20261231/`.

The bounded `SO_INCOMING_NAPI_ID` follow-up adds the producer-free zero default
and post-import `ENOPROTOOPT` set routing. Focused net-core tests pass 80/80
in debug and release; the workspace exercise passed 2,405 tests with no
failures or ignored cases. Image `43d2512d9f4e…` passes `xtask verify`; the
complete live differential is `DIFF-PASS` at 498 bytes per side, and the
pinned-QEMU matrix passed 20/20 with no retries. Runtime NAPI assignment and
other socket families remain open.
Evidence: `docs/evidence/smp-locking/netlink-incoming-napi-20261231/`.

The bounded `SO_DEVMEM_LINEAR`/`SO_DEVMEM_DMABUF` follow-up adds the pinned
unsupported-option results and common import ordering. Focused net-core tests
pass 81/81 in debug and release; the workspace exercise passed 2,406 tests with
no failures or ignored cases. Image `7aacb8bc9397…` passes `xtask verify`; the
complete live differential is `DIFF-PASS` at 363 bytes per side, and the
pinned-QEMU matrix passed 20/20 with no retries. Actual dmabuf/linear operations
remain open.
Evidence: `docs/evidence/smp-locking/netlink-devmem-unsupported-20261231/`.

`SO_RCVTIMEO`/`SO_SNDTIMEO` native 16-byte get/set and the negative-second zero
transition are implemented through the live syscall adapter. A fresh
unchanged-probe differential on image `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`
passes 1114 bytes per side, including the current-task `init`/PID 1 warning and
rate-limited path. See `docs/evidence/smp-locking/timeout-current-20270101/`.
General socket families, credential/user-namespace producers, listener/RCU
behavior, and the other SMP/foundation gates remain open.

`SO_PRIORITY`/`SO_DEBUG` bounded initial-credential paths are implemented and
verified by a fresh unchanged probe on image `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`
(1008 bytes per side; see `docs/evidence/smp-locking/priority-current-20270101/`).
The signed 0..6 range, capability fallback, u32 round trips, debug enable/clear,
short/negative lengths, and bad-pointer behavior match the pin. Real unprivileged
current-task transitions, user-namespace creation/mapping, exec credential
changes, LSM/audit effects, and general socket/SMP gates remain open.

Still open: other vendor/family canonicalization, heterogeneous AP CPUID
observation, auxiliary and multi-ID ACPI/OF MODALIAS, devt/DEVTYPE/class and
device-type variables, sysfs uevent show/store and synthetic events, general
destination and userspace netlink socket families/options, blocking waits,
namespaces, listener teardown,
allocation-failure injection, initcall-blacklist variants, and full
RCU/IRQ/online/early-timing/type-2 and other SMP gates. The fixed-Q35 reference
probe found no auxiliary device or LNXVIDEO object; that does not close the
auxiliary gate for other configurations or hot-add paths. The gdb callback
observation does not claim general userspace sysfs/netlink parity.

Review corrections and limits are in
[the range review](../../evidence/smp-locking/review-85-20261230/README.md).
The bounded init path now handles nonblocking receive, peek, ACKs and
short source addresses. General user copy faults, congestion and ancillary
data still need live comparisons.
