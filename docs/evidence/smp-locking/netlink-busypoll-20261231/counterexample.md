# SO_BUSY_POLL bounded design (scratch)

Pinned `include/uapi/asm-generic/socket.h:74` defines SO_BUSY_POLL=46, and the
reference defconfig has CONFIG_NET_RX_BUSY_POLL=y. The set branch at
`net/core/sock.c:1235-1240` rejects a negative int with EINVAL and otherwise
stores it in `sk_ll_usec` without a capability check. The get branch at
`sock.c:2070-2073` returns that field through the common four-byte result.
`sock_init_data_uid` initializes it from `sysctl_net_busy_read` at
`sock.c:3810-3813`; the probe observed the initial zero value.

Owner: the option constant, a per-socket unsigned `sk_ll_usec` field in the
existing UserNetlinkSocket record, generic get/set match arms,
and the x86 common four-byte set-import list. Before this change Rust has no
option constant, field, or match arm, so these operations return ENOPROTOOPT.

The distinguishing sequence is a new AF_NETLINK socket: get initially returns
0; sets of 0, 1, 7, and INT_MAX return 0 and produce those exact get values;
set -1 and a three-byte set return EINVAL without changing INT_MAX. Short,
zero and overlong gets retain the generic prefix/length behavior. Bad value
and length pointers return EFAULT, negative lengths return EINVAL, and invalid
levels or unknown options return ENOPROTOOPT. The old Rust image returned
ENOPROTOOPT for the new option paths; `before/` preserves that intentional
DIFF-FAIL and the reference control.

Runtime netns sysctl mutation and actual busy-poll scheduling are separate
obligations. SO_PREFER_BUSY_POLL and SO_BUSY_POLL_BUDGET have additional
capability rules and are not claimed by this unit.
