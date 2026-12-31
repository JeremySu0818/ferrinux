# SO_DEVMEM_LINEAR/SO_DEVMEM_DMABUF bounded design (scratch)

Pinned `include/uapi/asm-generic/socket.h:138-140` defines SO_DEVMEM_LINEAR=78
and SO_DEVMEM_DMABUF=79. Neither option has a case in the pinned generic
`sk_setsockopt` or `sk_getsockopt` switches. The set path performs the common
four-byte import at `net/core/sock.c:1214-1220`, then reaches the default
`-ENOPROTOOPT` at `sock.c:1678-1680`; get reaches the default at
`sock.c:2166-2170`.

Owner: the two option constants, their x86 common four-byte set-import entries,
and explicit post-import `ENOPROTOOPT` set arms in NetlinkSockets. Get remains
the generic default. Before this change Rust returned ENOPROTOOPT without the
pinned short-length and pointer-fault ordering.

The probe tests each option independently with a SO_BUSY_POLL=7 control. Valid
set/get returns ENOPROTOOPT; a three-byte set returns EINVAL; a bad pointer with
length four returns EFAULT; negative length returns EINVAL; invalid levels and
unknown options return ENOPROTOOPT; the control remains 7. Old Rust returned
ENOPROTOOPT for short sets and bad pointers instead of EINVAL/EFAULT;
`before/` preserves that intentional DIFF-FAIL.

Actual dmabuf/linear operations, other socket families, and their producers
remain open; no dmabuf state was invented.
