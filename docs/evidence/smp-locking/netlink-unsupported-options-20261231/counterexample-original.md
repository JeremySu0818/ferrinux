# SO_ZEROCOPY/SO_TXREHASH bounded design (scratch)

Upstream `include/uapi/asm-generic/socket.h:102,131` defines SO_ZEROCOPY=60 and
SO_TXREHASH=74. The set branch at `net/core/sock.c:1598-1613` returns
EOPNOTSUPP for AF_NETLINK because it is neither PF_RDS nor an allowed INET
protocol; the get branch at `sock.c:2126-2128` reads the default false
`SOCK_ZEROCOPY` flag. The TXREHASH set/get branches at `sock.c:1276-1287` and
`2158-2164` return EOPNOTSUPP when `sk_is_tcp` is false. The common four-byte
import and generic get length/fault rules are at `sock.c:1196-1220` and
`sock.c:2173-2180`.

Owner: option constants and generic get/set match arms in the existing
AF_NETLINK socket model and x86 adapter. No new persistent state is needed for
these unsupported-family paths. Before this change Rust has no option constants
or match arms, so these operations return ENOPROTOOPT.

Predicted sequence on a new AF_NETLINK socket: SO_ZEROCOPY get is 0 and
SO_TXREHASH get is -EOPNOTSUPP (-95); sets of 0, 1, -1, and 2 return -95 for
both options. A three-byte set returns -EINVAL (-22) before the family branch.
A two-byte SO_ZEROCOPY get returns the zero prefix and length 2; a two-byte
SO_TXREHASH get returns -95 and leaves length 2. Bad value/length pointers
return -EFAULT (-14), and a negative length returns -EINVAL (-22). These are
unsupported-family and generic ABI claims only. Real zerocopy, TCP retransmit,
and other socket-family behavior remain open.
