# `sk_setsockopt` Common Preamble and `do_sock_getsockopt` `optlen` Writeback Fix (`sockopt-preamble-optlen-20270101`)

## Upstream Contract (Pinned Linux `v7.3.9` @ `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`)

- `net/core/sock.c:1196-1235` (`sk_setsockopt`):
  1. Only `SO_BINDTODEVICE` (`25`) skips the four-byte preamble.
  2. Every other `SOL_SOCKET` option (including read-only options `SO_TYPE`,
     `SO_PROTOCOL`, `SO_DOMAIN`, `SO_ERROR`, timeout options `SO_RCVTIMEO_*`/
     `SO_SNDTIMEO_*`, `SO_LINGER`, `SO_MAX_PACING_RATE`, and unknown option
     numbers) first validates `optlen >= sizeof(int)` (`-EINVAL`) and runs
     `copy_from_sockptr(&val, optval, sizeof(val))` (`-EFAULT`) BEFORE
     `switch (optname)`.
- `net/socket.c:2478-2494` (`do_sock_getsockopt`) & `net/netlink/af_netlink.c:1748-1812` (`netlink_getsockopt`):
  - For `AF_NETLINK`, `level == SOL_SOCKET` enters `sk_getsockopt` (which does
    not write `optlen` back on `-ENOPROTOOPT`), whereas every `level != SOL_SOCKET`
    enters `ops->getsockopt_iter` (`netlink_getsockopt`) and unconditionally
    writes `opt.optlen` back via `copy_to_sockptr(optlen, &opt.optlen, sizeof(int))`
    even after `-ENOPROTOOPT`, returning `-EFAULT` if `optlen` is read-only.

## Defects Fixed

1. **Missing `sk_setsockopt` preamble on `SOL_SOCKET` fallthrough and timeout options**:
   - `InitSyscallSink::set_socket_option` duplicated per-group `optlen`/`optval`
     checks and omitted the preamble on read-only/unknown `SOL_SOCKET` options
     (returning `-ENOPROTOOPT` instead of `-EINVAL` for `optlen < 4` and `-EFAULT`
     for bad `optval`) and checked `optlen < 16` before reading the first four
     bytes on `SO_RCVTIMEO_*`/`SO_SNDTIMEO_*` (returning `-EINVAL` instead of
     `-EFAULT` for `4 <= optlen < 16` with an unmapped pointer).
   - Replaced the duplicated checks with Linux's single `SOL_SOCKET` preamble
     driven by `net_core::netlink::sk_setsockopt_preamble_len`.
2. **Missing `ops->getsockopt_iter` `optlen` writeback on unknown non-`SOL_SOCKET` options**:
   - `InitSyscallSink::get_socket_option` returned `-ENOPROTOOPT` directly for
     unhandled `level != SOL_SOCKET` options without writing `len` back to `optlen`.
   - Added `net_core::netlink::getsockopt_writes_back_optlen_on_error` and
     restored the `optlen` writeback (`-EFAULT` on read-only `optlen`).

## Verification Evidence

- Base HEAD: `b911abbc47f466e6f3c9eb5732a561ecb22ce3b7`
- Live differential probe (`SOP=`, same no-SSE `/init` ELF on pinned Linux `v7.3.9`
  `bzImage` vs Ferrinux via `tools/qemu/run_kernel.sh` on pinned QEMU 11.1.4;
  archived in `live-diff.tar.gz`):
  - Reference Linux:
    `SOP=-22,-14,-92,-14,-22,-14,-22,-22,-92,-14,-14,-14,-92,-92`
  - Before (`b911abbc`):
    `SOP=-92,-92,-92,-92,-92,-22,-22,-22,-92,-14,-92,-92,-92,-92`
    (7/14 divergences across `c0, c1, c3, c4, c5, c10, c11`.)
  - After (candidate image `17d241a87eae086a425cd75a091ce9d7ad32111f340b4f34c3bdbb7029890be9`):
    `SOP=-22,-14,-92,-14,-22,-14,-22,-22,-92,-14,-14,-14,-92,-92` (14/14 exact match).
- Green crate checks (`clippy.log`, `test-debug.log`, `test-release.log` in tarball):
  - `rustfmt --check rust/net/core/src/netlink.rs rust/net/core/tests/userspace_uevent.rs rust/arch/x86/kernel/kernel-x86-64/src/main.rs`
  - `cargo clippy --manifest-path rust/Cargo.toml --locked -p net-core --tests -- -D warnings`
  - `cargo test --manifest-path rust/Cargo.toml --locked -p net-core`: 130/130 passed (debug & release).
- Build & image verification (`build-d7e2d7b780a0.json.gz`,
  `dist/build-record-sockopt-preamble-optlen-20270101.json`, `build.log` in tarball):
  - Candidate image SHA-256: `17d241a87eae086a425cd75a091ce9d7ad32111f340b4f34c3bdbb7029890be9`
- Workspace exercise (`workspace-88fc42d6d7a5.json.gz`, `workspace.log.gz`,
  `exercise.log` in tarball): 2,618 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-ad5ea178838a.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

- `SO_BINDTODEVICE`, `SO_ATTACH_FILTER`/`SO_DETACH_FILTER`, cgroup BPF sockopt
  hooks, and additional `SOL_NETLINK` options (`NETLINK_PKTINFO`,
  `NETLINK_BROADCAST_ERROR`, `NETLINK_LISTEN_ALL_NSID`, `NETLINK_GET_STRICT_CHK`)
  remain open.
