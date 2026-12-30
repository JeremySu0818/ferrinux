# SO_PEERNAME bounded design

Upstream `include/uapi/asm-generic/socket.h:49` defines option 28.
`net/core/sock.c:1986-1997` calls `sock->ops->getname(..., 2)`, maps a negative
result to ENOTCONN, rejects `lv < len` with EINVAL, copies exactly `len` bytes,
and writes the resulting length through `lenout`. The netlink implementation at
`net/netlink/af_netlink.c:1131-1152` returns a 12-byte `sockaddr_nl`; any nonzero
`peer` selects `dst_portid` and the group mask derived from `dst_group`, while a
zero peer selects the bound local address. New destinations are zero, and
`netlink_connect` publishes the saved destination. The common optlen import and
negative-length rule are at `sock.c:1733-1756`.

Owner: the existing `UserNetlinkSocket` connected/destination state and
`NetlinkSockets::user_getname`, with a dedicated SO_PEERNAME branch in the x86
`get_socket_option` adapter. Before this change Rust has no option-28 constant or
match arm, so the option returns ENOPROTOOPT.

Predicted sequence on a new AF_NETLINK socket: the unconnected peer record is
family AF_NETLINK with pid/groups zero. A four-byte get returns the prefix and
length 4; a zero-length get succeeds with length 0; a 13-byte get returns EINVAL
and leaves length 13; a negative length returns EINVAL; a bad value pointer
returns EFAULT and leaves the input length unchanged. After connecting the
socket to pid 123/groups 1, the peer get returns pid 123 and groups 1 with
length 12. These are peer-state and generic ABI claims
only. LSM/security hooks, other socket families, and general socket behavior
remain open. The preserved reference boot confirmed every predicted record,
length, and error, while the old Rust boot returned `-ENOPROTOOPT`. Raw baseline
logs and the old image are under `before/`.
