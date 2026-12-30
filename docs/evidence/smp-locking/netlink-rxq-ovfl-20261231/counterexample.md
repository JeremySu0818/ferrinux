# SO_RXQ_OVFL bounded design (scratch)

Upstream: `include/uapi/asm-generic/socket.h:61` defines option 40.
`net/core/sock.c:1196-1220` requires a four-byte set input and normalizes any
nonzero value to one; `sock.c:1545-1547` stores `SOCK_RXQ_OVFL`. The generic get
path at `sock.c:1733-1758,2030-2032,2173-2180` returns that flag, copies at most
four bytes, and writes the resulting length. Negative lengths fail with EINVAL;
short sets fail before reading the value; short gets copy the requested prefix.

Owner: a per-socket boolean in `UserNetlinkSocket`, initialized false and
accessed through `user_set_socket_option`/`user_socket_option` and the existing
x86 generic socket-option adapter. Current Rust has no option-40 constant,
field, or match arm, so both operations return ENOPROTOOPT.

Distinguishing input: create a new AF_NETLINK socket and get option 40. The
reference returns 0 with length 4; current Rust returns -ENOPROTOOPT. Set 1, 2,
0, and -1 and read after each: reference values are 1, 1, 0, 1. A three-byte set
returns -EINVAL; a bad value pointer returns -EFAULT; a two-byte get returns the
low two bytes of the flag and length 2; a bad get pointer returns -EFAULT without
a length write; a negative length returns -EINVAL. These are option-state claims
only. Receive-queue-overflow ancillary notification and general socket behavior
remain open.
