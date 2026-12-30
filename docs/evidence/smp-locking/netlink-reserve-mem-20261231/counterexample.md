# SO_RESERVE_MEM bounded design (scratch)

Pinned `include/uapi/asm-generic/socket.h:129` defines SO_RESERVE_MEM=73.
The set branch at `net/core/sock.c:1661-1675` first rejects values outside
0..SZ_1G with EINVAL, then computes delta and calls `sock_reserve_memory` for
nonnegative deltas. That helper at `sock.c:1032-1042` returns EOPNOTSUPP when
`!sk_is_tcp(sk)`, including a zero delta. The get branch at `sock.c:2154-2156`
reads the default zero `sk_reserved_mem`; initialization is at `sock.c:2546`.
The common four-byte set import and generic get copy rules are at `sock.c`
1196-1220 and 1733-1758,2173-2180.

Owner: the option constant and generic get/set match arms in the existing
AF_NETLINK socket model and x86 adapter. No reserved-memory state should be
published by these unsupported-family sets. Before this change Rust has no
option constant or match arm, so these operations return ENOPROTOOPT.

Predicted sequence on a new AF_NETLINK socket: get returns 0 with length 4;
sets of 0, 1, SZ_1G return -EOPNOTSUPP (-95), while -1, SZ_1G+1, INT_MIN and
INT_MAX return -EINVAL (-22) before the family branch. Every failed set leaves
the get result zero. A three-byte set returns -22 before pointer access. A
two-byte get returns a two-byte zero prefix and length 2; a zero-length get
performs no value copy and writes length 0; an eight-byte input length copies
four bytes and writes length 4. Bad set/get value pointers return -EFAULT
(-14), a bad optlen pointer returns -14, and negative set/get lengths return
-EINVAL (-22). Invalid level and unknown option return -ENOPROTOOPT (-92).
These are unsupported-family and generic ABI claims only. Real reserved
memory accounting, memcg charging, page rounding, and TCP behavior remain open.
