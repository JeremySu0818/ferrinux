# SO_RCVMARK bounded design (scratch)

Upstream: `include/uapi/asm-generic/socket.h:133` defines option 75.
`net/core/sock.c:1196-1220` requires a four-byte set input and normalizes any
nonzero value to one; `sock.c:1537-1539` stores `SOCK_RCVMARK` without a
capability check. The generic get at `sock.c:2022-2024` reads that flag, and
`sock.c:2173-2180` copies at most four bytes and writes the resulting length.
Negative lengths fail with EINVAL; short sets fail before reading the value;
short gets copy the requested prefix.

Owner: a per-socket boolean in `UserNetlinkSocket`, initialized false and
accessed through `user_set_socket_option`/`user_socket_option` and the existing
x86 generic socket-option adapter. Current Rust has no option-75 constant,
field, or match arm, so these operations return ENOPROTOOPT.

Distinguishing input: create a new AF_NETLINK socket and get option 75. The
reference returns 0 with length 4; current Rust returns -ENOPROTOOPT. Set 1, 2,
0, and -1 and read after each: reference values are 1, 1, 0, 1. A three-byte set
returns -EINVAL; a bad value pointer returns -EFAULT; a two-byte get returns the
low two bytes of the flag and length 2; a bad get pointer returns -EFAULT without
a length write; a negative length returns -EINVAL. These are option-state claims
only. Mark behavior and general socket behavior remain open.
