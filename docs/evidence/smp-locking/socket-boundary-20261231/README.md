# Socket/Netlink Syscall Boundary Parity (`socket-boundary-20261231`)

## Upstream Contract

- `net/socket.c:1968-1984` (`__sys_bind`), `2148-2161` (`__sys_connect`),
  `2253-2279` (`__sys_sendto`), `2590-2654` (`__copy_msghdr` /
  `copy_msghdr_from_user`), `2656-2690` (`____sys_sendmsg`), `2730-2750`
  (`__sys_sendmsg`), and `2985-3005` (`__sys_recvmsg`).
- `net/netlink/af_netlink.c:1848-1895` (`netlink_sendmsg`),
  `net/core/scm.c:167-244` (`__scm_send`), `include/linux/socket.h:142-177,352`
  (`CMSG_FIRSTHDR`/`CMSG_OK`/`CMSG_NXTHDR`, `MSG_CMSG_COMPAT = 0x80000000`
  under `CONFIG_COMPAT=y`), and `net/core/net_namespace.c:401`
  (`sysctl_optmem_max = 128 * 1024`).

## Mismatches Fixed

1. `InitSyscallSink::socket_fd` only treated `fd < 3` as `-ENOTSOCK`, returning
   `-EBADF` on open regular initramfs file descriptors (`INIT_FILES`, `fd >= 3`)
   for `bind`, `connect`, `getsockname`, `setsockopt`, etc.
2. `InitSyscallSink::connect` checked `ENOTSOCK` before `move_addr_to_kernel`,
   diverging from `__sys_connect` (`EBADF` -> `move_addr_to_kernel` ->
   `ENOTSOCK`).
3. `InitSyscallSink::sendmsg` and `recvmsg` did not reject `MSG_CMSG_COMPAT`
   (`0x80000000`) with `-EINVAL` before fd lookup.
4. `InitSyscallSink::sendmsg` ran `msg_iovlen > UIO_MAXIOV` / `import_iovec`
   before `move_addr_to_kernel(msg_name)`, checked `namelen < 12` before
   `MSG_OOB` and `len == 0` (`-ENODATA`), and unconditionally returned
   `-EOPNOTSUPP` for any nonzero `msg_controllen` instead of `-ENOBUFS`
   (`> INT_MAX` / `>= optmem_max`), `-EFAULT` (unmapped `msg_control`),
   `CMSG_FIRSTHDR` empty loop (`controllen < 16`), and `__scm_send` (`-EINVAL`
   on invalid `CMSG_OK` or `SOL_SOCKET`/`SCM_RIGHTS`).
5. `InitSyscallSink::sendto_buffer` checked `addr_len < 12` before `MSG_OOB`
   (`-EOPNOTSUPP`) and `len == 0` (`-ENODATA`).

## Live Differential Verification

The same static no-SSE x86-64 `/init` ELF ran 20 discriminating cases on pinned
Linux `v7.3.9` (`bzImage`) and Ferrinux on pinned QEMU 11.1.4:

- **Pinned Linux** (`probe-before-725b26802100.json.gz`, `probe-before2.tar.gz`):
  `SKB=NNNNFNBIIFDOUF+IIDOI -88,-88,-88,-88,-14,-88,-9,-22,-22,-14,-61,-95,-105,-14,16,-22,-22,-61,-95,-22`
- **Before fix (`0da68d51`)** (`probe-before-725b26802100.json.gz`):
  `SKB=BBBNNBBBBMIIOOOOOII0 -9,-9,-9,-88,-88,-9,-9,-9,-9,-90,-22,-22,-95,-95,-95,-95,-95,-22,-22,0`
- **Candidate (`14249363…`)** (`probe-after-2af567680fab.json.gz`, `probe-after.tar.gz`):
  `SKB=NNNNFNBIIFDOUF+IIDOI -88,-88,-88,-88,-14,-88,-9,-22,-22,-14,-61,-95,-105,-14,16,-22,-22,-61,-95,-22` (20/20 exact match).

Preserved prior probe attempts: `failed-probe-d8ed7a63cee3.json.gz` (wrong flag
name `--initrd`) and `probe-before-7a2fb95401a3.json.gz` / `probe-before.tar.gz`
(initial SSE-compiled `/init` timed out on Ferrinux while recording the Linux
reference vector).

## Gates

- `rustfmt --check` and `cargo clippy --locked -p net-core --tests -- -D warnings`: pass.
- `net-core` unit/integration tests (`build-and-unit-logs.tar.gz` -> `debug.log`,
  `release.log`): 125 passed (including 3 new `control_cmsg.rs` tests), 0 failed
  in both debug and release.
- Kernel build & verify (`build-b7bc3a0f5bfc.json.gz`,
  `dist/build-record-socket-boundary-20261231.json`): image SHA-256
  `14249363baa21e8c17127b99111e106f4de15ed5900912d74998d6faa1d78e18`.
- Workspace tests (`workspace-e275fef695e0.json.gz`, `workspace.log.gz`):
  2607 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-9df14cf6a712.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

Full `SCM_CREDENTIALS` pid/uid/gid override, dynamic `net.core.optmem_max`
sysctl updates, `netlink_allowed(NL_CFG_F_NONROOT_SEND)` / `uevent_net_rcv_skb`
capability enforcement, and ring-3 SSE (`CR4.OSFXSR`) remain open for dedicated
follow-up commits.
