# AF_NETLINK priority/CMSG differential — 2027-01-01

A temporary two-socket probe used real `bind`, `sendto`, and `recvmsg` syscalls
on AF_NETLINK/`NETLINK_KOBJECT_UEVENT`. The sender set `SO_PRIORITY=7`; the
receiver set `SO_RCVPRIORITY=1` and supplied a 64-byte control buffer.

## Conditions and identities

- Pinned reference kernel:
  `/home/jeremy/ferrinux-ref/builds/defconfig-20261217T021654Z/arch/x86/boot/bzImage`
  (`eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`).
- Rust image:
  `d43dd36441e6b138d9130ebd7a8f7fc0675c32723ca20f08793e3e20802fec7d`.
- QEMU 11.1.4, q35, `qemu64`, 2048 MiB, four CPUs,
  `console=ttyS0 panic=-1 nokaslr`, marker `PRIORITY-CMSG:done`.
- The probe and initramfs are preserved here; their hashes are recorded in
  `inputs.sha256`.

The reference reached the marker with QEMU exit `0`; Rust reached it through
`isa-debug-exit` with exit `99`. The comparison covers the complete probe
transcript, not the different shutdown mechanisms.

## Result

`comparison.txt` reports **DIFF-PASS; complete probe transcript 157 bytes per
side**. Both sides return `RECV_LEN=0` and emit no priority CMSG on this
AF_NETLINK path. The pinned `netlink_recvmsg` calls `scm_recv`, not the generic
`__sock_recv_cmsgs` path used by other protocol families. No netlink CMSG
implementation is required or justified by this probe.

Raw logs and metadata, the probe source, initramfs, and comparison report are
preserved here. Other protocol families and their ancillary delivery remain
separate open obligations.
