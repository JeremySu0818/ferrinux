# SO_PASSSEC bounded design (scratch)

Pinned `include/uapi/asm-generic/socket.h:54` defines SO_PASSSEC=34, and the
reference defconfig has CONFIG_SECURITY_NETWORK=y. The set branch at
`net/core/sock.c:1568-1573` stores `valbool` when `sk_may_scm_recv(sk)` is
true; the get branch at `sock.c:2007-2012` returns that flag. The helper at
`include/net/sock.h:3009-3013` explicitly includes AF_NETLINK, so no
credential or capability assumption is needed for this bounded state path.
The common four-byte import and generic get copy rules are at `sock.c`
1196-1220 and 1733-1758,2173-2180.

Owner: the option constant, a per-socket `sk_scm_security` boolean in the
existing UserNetlinkSocket record, and generic get/set match arms plus the
x86 set-import list. Before this change Rust has no option constant, field,
or match arm, so these operations return ENOPROTOOPT.

Predicted sequence on a new AF_NETLINK socket: get returns 0 with length 4.
Sets of 0, 1, 2, and -1 return 0 and produce get values 0, 1, 1, and 1.
A three-byte set returns -22 before pointer access. A two-byte get returns a
two-byte prefix and length 2; a zero-length get performs no value copy and
writes length 0; an eight-byte input length copies four bytes and writes
length 4. Bad set/get value pointers return -EFAULT (-14), a bad optlen
pointer returns -14, and negative set/get lengths return -EINVAL (-22).
Invalid level and unknown option return -ENOPROTOOPT (-92). LSM/security
hooks, SCM_SECURITY ancillary delivery, and other socket families remain open.
