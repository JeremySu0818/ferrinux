# SO_INCOMING_NAPI_ID bounded design (scratch)

Pinned `include/uapi/asm-generic/socket.h:94` defines SO_INCOMING_NAPI_ID=56,
and the reference defconfig has CONFIG_NET_RX_BUSY_POLL=y. The get branch at
`net/core/sock.c:2108-2116` returns `sk_napi_id`, aggregating invalid IDs to
zero. `sock_init_data_uid` initializes that field to zero at `sock.c:3810-3813`;
the pinned netlink path has no NAPI assignment producer. Thus a new AF_NETLINK
socket returns zero. There is no set case, so the generic default at
`sock.c:2166-2170` returns ENOPROTOOPT after the common four-byte import at
`sock.c:1214-1220`. Generic get copy rules are at `sock.c:1733-1758,2173-2180`.

Owner: the option constant, a zero-default get arm, a post-import ENOPROTOOPT
set arm, and the x86 common import entry. Before this change Rust returned
ENOPROTOOPT for get and did not perform the pinned set pointer/length ordering.

The probe confirms initial get 0 with length 4, sets of 0, 1, and -1 returning
ENOPROTOOPT, short set returning EINVAL, bad set/get pointers returning EFAULT,
negative lengths returning EINVAL, short/zero/overlong gets preserving the
prefix and length rules, invalid levels and unknown options returning
ENOPROTOOPT, and a SO_BUSY_POLL=7 control remaining unchanged. Old Rust
returned ENOPROTOOPT for get and for short/bad-pointer sets; `before/` preserves
that intentional DIFF-FAIL.

Runtime NAPI assignment and other socket families remain open; no NAPI state
or scheduler was invented.
