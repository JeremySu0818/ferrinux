# Netlink Non-Root Send & Kernel Uevent Capability Enforcement (`netlink-nonroot-send-20261231`)

## Upstream Contract

- `net/netlink/af_netlink.c:849-854` (`__netlink_ns_capable`), `:905-909`
  (`netlink_allowed`), `:1109-1111` (`netlink_connect`), `:1872-1889`
  (`netlink_sendmsg`).
- `lib/kobject_uevent.c:756-760` (`uevent_net_rcv_skb` requiring
  `netlink_ns_capable(skb, net->user_ns, CAP_SYS_ADMIN)` with extack
  `"missing CAP_SYS_ADMIN capability"`) and `:779` (`NL_CFG_F_NONROOT_RECV`
  only; no `NL_CFG_F_NONROOT_SEND`).
- `net/core/rtnetlink.c:7221` (`NL_CFG_F_NONROOT_RECV` only).
- `include/uapi/linux/capability.h:205,281` (`CAP_NET_ADMIN = 12`,
  `CAP_SYS_ADMIN = 21`).

## Security Vulnerability Fixed

1. `NetlinkSockets::user_connect` and `user_sendmsg_scattered_impl` omitted
   `netlink_allowed(sock, NL_CFG_F_NONROOT_SEND)` (`CAP_NET_ADMIN` in the
   socket's user namespace), allowing an unprivileged task (after `setuid(1000)`)
   to connect to or spoof multicast/unicast `NETLINK_KOBJECT_UEVENT` and
   `NETLINK_ROUTE` packets to arbitrary peer port IDs or multicast groups and
   trigger unintended autobinding.
2. Kernel `NETLINK_KOBJECT_UEVENT` input (`uevent_net_rcv_skb`) omitted
   `netlink_ns_capable(skb, net->user_ns, CAP_SYS_ADMIN)`, allowing an
   unprivileged task to inject forged kernel uevents (`portid = 0`, `SEQNUM=`)
   broadcast to group 1 instead of returning an `NLMSG_ERROR` ACK carrying
   `-EPERM` and `NLMSGERR_ATTR_MSG = "missing CAP_SYS_ADMIN capability\0"`.

## Live Differential Verification

The same static no-SSE x86-64 `/init` ELF exercised 14 cases after `setuid(1000)`
on pinned Linux `v7.3.9` (`bzImage`) and Ferrinux on pinned QEMU 11.1.4:

- **Pinned Linux** (`probe-before-e9e133c706bf.json.gz`, `probe-before2.tar.gz`):
  `NLS=0PPPPPP00+PA++ 0,-1,-1,-1,-1,-1,-1,0,0,24,-1,-11,24,24 A=84`
- **Before fix (`3c44e565`)** (`probe-before-e9e133c706bf.json.gz`):
  `NLS=0000++++0+0?++ 0,0,0,0,24,24,24,4294963199,0,24,0,-105,24,24 A=36`
- **Candidate (`15de6caa…`)** (`probe-after-e1b0b7280072.json.gz`, `probe-after.tar.gz`):
  `NLS=0PPPPPP00+PA++ 0,-1,-1,-1,-1,-1,-1,0,0,24,-1,-11,24,24 A=84` (14/14 + `A=84` exact match).

Preserved earlier probe attempt: `probe-before-c717e7094ff9.json.gz` /
`probe-before.tar.gz` (before adding 100 ms `nanosleep` flush before PID-1 exit).

## Gates

- `rustfmt --check` and `cargo clippy --locked -p net-core --tests -- -D warnings`: pass.
- `net-core` unit/integration tests (`build-and-unit-logs.tar.gz` -> `debug.log`,
  `release.log`): 127 passed (including 2 new `netlink_nonroot_send.rs` tests),
  0 failed in both debug and release.
- Kernel build & verify (`build-9618513a7e7d.json.gz`,
  `dist/build-record-netlink-nonroot-send-20261231.json`): image SHA-256
  `15de6caa688d1c6dc0946db71e66af8521872a082d4f547cc3bca2f12aa9d2c9`.
- Workspace tests (`workspace-b46b37de8da3.json.gz`, `workspace.log.gz`):
  2609 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-8799888ddf7f.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

Non-initial user namespaces, `rtnetlink_rcv_msg` opener `file_ns_capable` check,
and `NETLINK_USERSOCK` / general netlink protocol table flags remain open.
