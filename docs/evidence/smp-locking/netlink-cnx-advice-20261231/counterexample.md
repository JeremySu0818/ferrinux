# SO_CNX_ADVICE bounded design (scratch)

Pinned `include/uapi/asm-generic/socket.h:88` defines SO_CNX_ADVICE=53. The
set branch at `net/core/sock.c:1593-1596` calls `dst_negative_advice` only
when the imported int is 1; every other value has no branch effect. The common
four-byte import is at `sock.c:1214-1220`.

For AF_NETLINK, that call has no effect. `sk_alloc` uses `__GFP_ZERO` at
`sock.c:2306-2312`, so the initial txhash and destination cache are zero/NULL.
`sk_rethink_txhash` at `include/net/sock.h:2187-2194` needs a nonzero txhash
and enabled rehash, while `__dst_negative_advice` at `sock.h:2216-2225` needs
a destination with a negative-advice operation. The pinned netlink path has
no `sk_set_txhash`, `sk_setup_caps`, or `sk_dst_set` caller; those producers
are in the IPv4/IPv6 paths, not netlink. Thus the value-1 call is a bounded
no-op, not a general route-cache implementation.

Owner: the option constant, the x86 common four-byte set-import entry, and a
commented no-op set arm in NetlinkSockets. Get remains the pinned generic
ENOPROTOOPT because there is no SO_CNX_ADVICE get case. Before this change
Rust rejected the set with ENOPROTOOPT.

The probe sets SO_BUSY_POLL=7 as a neighboring control, then tries SO_CNX_ADVICE
values 0, 1, 2, -1, INT_MAX, and INT_MIN. The reference returns 0 for every
set and preserves the control value 7. Short set returns EINVAL, a bad value
pointer returns EFAULT, negative length returns EINVAL, invalid levels and
unknown options return ENOPROTOOPT, and close succeeds. Old Rust returned
ENOPROTOOPT for the new sets; `before/` preserves that intentional DIFF-FAIL.
