# SO_TIMESTAMP/SO_TIMESTAMPNS bounded design

Upstream `include/uapi/asm-generic/socket.h:109-115` defines old options 29/35
and new options 63/64. `net/core/sock.c:828-853` implements the shared helper:
enable clears/sets `SOCK_RCVTSTAMP` and `SOCK_RCVTSTAMPNS`, and a nonzero value
also sets `SOCK_TSTAMP_NEW` to the old/new selector and enables `SOCK_TIMESTAMP`.
A zero value clears the receive and nanosecond flags but does not clear
`SOCK_TSTAMP_NEW` or `SOCK_TIMESTAMP`. The get branches at `sock.c:1832-1848`
are not simple copies of one boolean: old timestamp requires receive && !new &&
!nanoseconds; new timestamp requires receive && new (nanoseconds do not suppress
it); old nanoseconds requires nanoseconds && !new; new nanoseconds requires
nanoseconds && new. The common four-byte import and get length/fault rules are
at `sock.c:1196-1220` and `sock.c:2173-2180`.

Owner: per-socket timestamp flags in `UserNetlinkSocket`, initialized zero and
accessed through `user_set_socket_option`/`user_socket_option` and the x86
generic socket-option adapter. Before this change Rust has no option constants,
fields, or match arms, so these operations return ENOPROTOOPT.

Predicted sequence on a new AF_NETLINK socket (gets are ordered OLD, OLD_NS,
NEW, NEW_NS): initial 0,0,0,0; OLD(1) -> 1,0,0,0; NEW(1) -> 0,0,1,0; OLD_NS(1)
-> 0,1,0,0; NEW_NS(1) -> 0,0,1,1; OLD(0) -> 0,0,0,0; NEW(1) -> 0,0,1,0;
OLD(1) -> 1,0,0,0; NEW_NS(1) -> 0,0,1,1; NEW_NS(0) -> 0,0,0,0; OLD_NS(2)
-> 0,1,0,0; NEW(-1) -> 0,0,1,0. A three-byte set returns -EINVAL without
changing state; bad pointers return -EFAULT; a two-byte get of NEW returns the
prefix and length 2; a negative length returns -EINVAL. These are flag-state
and generic ABI claims only. SO_TIMESTAMPING records, PHC binding, global
timestamp enablement, timestamp generation, and ancillary delivery remain open.
The global operation is separately visible at `net/core/dev.c:2394-2452`, where
`net_enable_timestamp`/`net_disable_timestamp` update static-key and workqueue
state; it is not substituted by this per-socket model. The preserved reference
boot confirmed every predicted transition and generic error, while the old Rust
boot returned `-ENOPROTOOPT`. Raw baseline logs and the old image are under
`before/`.
