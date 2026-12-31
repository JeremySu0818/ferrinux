# SO_DEVMEM_DONTNEED bounded design (scratch)

Pinned `include/uapi/asm-generic/socket.h:142` defines SO_DEVMEM_DONTNEED=80,
and the reference defconfig has CONFIG_PAGE_POOL=y. The set branch at
`net/core/sock.c:1299-1302` calls `sock_devmem_dontneed` after the common
four-byte import at `sock.c:1214-1220`. For AF_NETLINK, `sk_is_tcp` is false,
so the helper returns EBADF at `sock.c:1095-1096` before token-length
validation, allocation, or fragment processing at `sock.c:1098-1142`.

Owner: the option constant, the x86 common four-byte set-import entry, and a
non-TCP EBADF set arm in NetlinkSockets. Get remains the generic ENOPROTOOPT
because there is no SO_DEVMEM_DONTNEED get case. Before this change Rust
returned ENOPROTOOPT for the set instead of the pinned EBADF/EINVAL/EFAULT
ordering.

The probe uses a new AF_NETLINK socket and a SO_BUSY_POLL=7 control. Declared
lengths 4, 5, 8, and 4096 return EBADF, including 4096 with only a four-byte
valid buffer because the non-TCP guard precedes token validation. Lengths 3
and 0 return EINVAL before pointer access; a bad pointer with length 4 returns
EFAULT, while the same bad pointer with length 3 returns EINVAL. Negative
length returns EINVAL, invalid levels and unknown options return ENOPROTOOPT,
and the control remains 7. Old Rust returned ENOPROTOOPT for the new sets;
`before/` preserves that intentional DIFF-FAIL.

TCP token allocation, dmabuf fragment processing, and other socket families
remain open; no allocator or fragment model was substituted.
