# SO_INCOMING_CPU bounded design

Upstream `include/uapi/asm-generic/socket.h:80` defines option 49.
`net/core/sock.c:1589-1591` calls `reuseport_update_incoming_cpu`; the no-callback
branch at `net/core/sock_reuseport.c:65-76` writes the signed `int` directly and
returns. AF_NETLINK has no reuseport callback in the pinned path. The get branch
at `sock.c:2091-2093` reads the same field, and `sock.c:3818` initializes it to
-1. The common four-byte import and generic get length/fault rules are at
`sock.c:1196-1220` and `sock.c:2173-2180`.

Owner: a per-socket signed `incoming_cpu` field in `UserNetlinkSocket`, initialized
-1 and accessed through `user_set_socket_option`/`user_socket_option` and the x86
generic socket-option adapter. The pinned netlink path does not assign
`sk_reuseport_cb` (and socket allocation is zeroed), so the no-callback branch
is the live one. Before this change Rust has no option constant, field, or match
arm, so these operations return ENOPROTOOPT.

Predicted sequence on a new AF_NETLINK socket: initial get is -1; sets 0, 3, -1,
INT_MAX, INT_MIN, and 1 return 0 and read back the same signed values. A
three-byte set returns -EINVAL without changing state; bad pointers return
-EFAULT; a two-byte get of the final value 1 returns the prefix and length 2; a
negative length returns -EINVAL. These are direct per-socket state and generic
ABI claims only. Reuseport accounting and CPU selection/scheduling for families
with a reuseport callback remain open; no scheduling behavior is claimed for
AF_NETLINK. The preserved reference boot confirmed every predicted signed value
and generic error, while the old Rust boot returned `-ENOPROTOOPT`. Raw baseline
logs and the old image are under `before/`.
