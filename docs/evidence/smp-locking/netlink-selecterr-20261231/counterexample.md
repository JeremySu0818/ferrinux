# SO_SELECT_ERR_QUEUE bounded design

Upstream: `include/uapi/asm-generic/socket.h:72` defines option 45.
`net/core/sock.c:1557-1559` stores `SOCK_SELECT_ERR_QUEUE` with the common
`valbool` normalization; `sock.c:2066-2068` reads the same flag. The common
four-byte import and generic get length/fault rules are at `sock.c:1196-1220`
and `sock.c:2173-2180`.

Owner: a per-socket boolean in `UserNetlinkSocket`, initialized false and
accessed through `user_set_socket_option`/`user_socket_option` and the x86
generic socket-option adapter. Before this change, Rust had no option-45
constant, field, or match arm, so these operations returned ENOPROTOOPT.

The predicted distinguishing sequence on a new AF_NETLINK socket was: initial
get is 0; sets 1, 2, 0, and -1 return 0 and read back 1, 1, 0, and 1. A
three-byte set returns -EINVAL without changing the flag; bad pointers return
-EFAULT; a two-byte get returns the requested prefix and length 2; a negative
length returns -EINVAL. The preserved reference boot confirmed those results,
while the old Rust boot returned -ENOPROTOOPT. These are flag-state and generic
ABI claims only. Error-queue selection, delivery, and ancillary error-queue
behavior remain open. Raw baseline logs and the old image are under `before/`.
