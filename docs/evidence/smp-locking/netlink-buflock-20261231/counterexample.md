# SO_BUF_LOCK bounded design (scratch)

Upstream: `include/uapi/asm-generic/socket.h:127` defines option 72.
`include/uapi/linux/socket.h:29-32` defines `SOCK_SNDBUF_LOCK=1`,
`SOCK_RCVBUF_LOCK=2`, and `SOCK_BUF_LOCK_MASK=3`. `net/core/sock.c:1652-1659`
rejects values with bits outside that mask and replaces only the masked bits in
`sk->sk_userlocks`; `sock.c:2150-2152` returns the masked value. The common
four-byte import and generic get length/fault rules are at `sock.c:1196-1220`
and `sock.c:2173-2180`. `SO_SNDBUF` sets `SOCK_SNDBUF_LOCK` at `sock.c:1338-1354`.

Owner: the existing `UserNetlinkSocket::userlocks` bitmask, initialized to zero
and accessed through `user_set_socket_option`/`user_socket_option` and the x86
generic socket-option adapter. Current Rust has no option-72 constant or match
arms, so option-72 operations return ENOPROTOOPT.

Predicted distinguishing sequence on a new AF_NETLINK socket: initial get is 0;
sets 1, 2, 3, and 0 return 0 and read back 1, 2, 3, and 0; sets 4 and -1 return
-EINVAL and leave the prior mask unchanged. `SO_SNDBUF` then sets bit 0, and a
SO_BUF_LOCK set of 2 clears it while returning mask value 2. A three-byte set
returns -EINVAL without changing the mask; bad pointers return -EFAULT; a
two-byte get returns the requested prefix and length 2; a negative length
returns -EINVAL. These are mask-state and generic ABI claims only. Buffer-lock
effects on actual send/receive-buffer moderation and enforcement remain open.
