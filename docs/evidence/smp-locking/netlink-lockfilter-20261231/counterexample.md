# SO_LOCK_FILTER bounded design (scratch)

Upstream: `include/uapi/asm-generic/socket.h:70` defines option 44.
`net/core/sock.c:1521-1526` implements `SOCK_FILTER_LOCKED`: if the flag is
already set and the requested `valbool` is zero, return `-EPERM`; otherwise store
`valbool`. The get branch at `sock.c:2058-2060` reads the same flag. The common
four-byte import and generic get length/fault rules are at `sock.c:1196-1220`
and `sock.c:2173-2180`.

Owner: a per-socket boolean in `UserNetlinkSocket`, initialized false and
accessed through `user_set_socket_option`/`user_socket_option` and the x86
generic socket-option adapter. Current Rust has no option-44 constant, field, or
match arm, so these operations return ENOPROTOOPT.

Predicted distinguishing sequence on a new AF_NETLINK socket: initial get is 0;
set 0 succeeds and reads 0; set 1 succeeds and reads 1; set 0 returns -EPERM and
leaves 1; set 2 succeeds as valbool 1 and reads 1; set 0 again returns -EPERM and
leaves 1. A three-byte set returns -EINVAL without changing the flag; bad
pointers return -EFAULT; a two-byte get returns the requested prefix and length
2; a negative length returns -EINVAL. These are flag-state and generic ABI claims
only. Filter attachment, detachment, and their locking effects remain open.
