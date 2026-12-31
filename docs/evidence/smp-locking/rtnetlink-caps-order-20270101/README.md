# rtnetlink_rcv_msg Capability, Opener `file_cred`, and Validation Order Fix (`rtnetlink-caps-order-20270101`)

## Upstream Contract (Pinned Linux `v7.3.9` @ `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`)

- `net/core/rtnetlink.c:7042-7070` (`rtnetlink_rcv_msg`):
  1. Reject `nlh->nlmsg_type > RTM_MAX` (`123`, `include/uapi/linux/rtnetlink.h:205-206`)
     with `-EOPNOTSUPP`.
  2. Return `0` when `nlmsg_len(nlh) < sizeof(struct rtgenmsg)` (`1` byte, i.e.,
     `nlmsg_len == 16`) before capability checks or handler parsing.
  3. Derive `kind = rtnl_msgtype_kind(type - RTM_BASE) = (type - 16) & 0x3`
     (`include/net/rtnetlink.h:22-32`).
  4. When `kind != RTNL_KIND_GET (2)`, enforce `netlink_net_capable(skb, CAP_NET_ADMIN)`
     (`net/netlink/af_netlink.c:848-854,899-902`) BEFORE dispatching to `rtnl_setlink`
     or returning `-EOPNOTSUPP`.
- `__netlink_ns_capable` (`af_netlink.c:848-854`):
  - Requires `ns_capable(net->user_ns, CAP_NET_ADMIN)` on the current sender AND,
    unless `NETLINK_SKB_DST` was set by an explicit destination `msg_name`
    (`af_netlink.c:1884`), `file_ns_capable(file, net->user_ns, CAP_NET_ADMIN)` on
    the socket opener's `file_cred`.

## Defects Fixed

1. **Opener `file_cred` bypass (privilege escalation)**: `rtnl_setlink` checked only
   current sender `cred` and ignored `socket.file_cred`. A `NETLINK_ROUTE` socket
   opened by an unprivileged user (without `CAP_NET_ADMIN`) could be used by a
   privileged process via `sendmsg` with `msg_name == NULL` to execute `RTM_SETLINK`,
   returning `0` instead of `-EPERM`.
2. **Wrong `rtnetlink_rcv_msg` validation order**:
   - `parse_link_attrs` ran before `CAP_NET_ADMIN`, returning `-EINVAL` instead of
     `-EPERM` for unprivileged short or malformed `RTM_SETLINK` messages.
   - 16-byte (`nlmsg_len == 0 < sizeof(struct rtgenmsg)`) `RTM_SETLINK` requests
     returned `-EINVAL` instead of `0`.
   - Unprivileged non-GET requests (`RTM_NEWLINK`, `RTM_DELLINK`, `RTM_MAX`) returned
     `-EOPNOTSUPP` instead of `-EPERM`.

## Verification Evidence

- Base HEAD: `e7370de2213413bf6a4ef926c3e03744af2d4225`
- Live differential probe (`RTN=`, same no-SSE `/init` ELF on pinned Linux `v7.3.9`
  `bzImage` vs Ferrinux on pinned QEMU 11.1.4):
  - Reference Linux: `RTN=O0PPPPPPP00IO0 -95,0,-1,-1,-1,-1,-1,-1,-1,0,0,-22,-95,0 U=0,0`
  - Before (`e7370de2`, `probe-before-7dbd9afe3696.json.gz`, `probe-before.tar.gz`):
    `RTN=OIIIOOPO00IIO0 -95,-22,-22,-22,-95,-95,-1,-95,0,0,-22,-22,-95,0 U=0,0`
    (8/14 mismatches, including Case 8 `fd_unpriv` `msg_name=NULL` bypass returning `0`).
  - After (candidate image `d060acccdc241277b6c638d0a7efc53057be8e56d48095a2d862bcbece88092e`,
    `probe-after-f802ee415fb9.json.gz`, `probe-after.tar.gz`):
    `RTN=O0PPPPPPP00IO0 -95,0,-1,-1,-1,-1,-1,-1,-1,0,0,-22,-95,0 U=0,0` (14/14 exact match).
- Red unit reproduction (`red.log` in `build-and-unit-logs.tar.gz`):
  `rtnetlink_rcv_msg_checks_max_rtgenmsg_and_opener_cred_before_parse` failed before
  the fix (`left: -22, right: 0`).
- Green crate checks (`clippy.log`, `test-debug.log`, `test-release.log` in tarball):
  - `rustfmt --check rust/net/core/src/rtnetlink.rs rust/net/core/src/uevent.rs rust/net/core/tests/rtnetlink.rs`
  - `cargo clippy --manifest-path rust/Cargo.toml --locked -p net-core --tests -- -D warnings`
  - `cargo test --manifest-path rust/Cargo.toml --locked -p net-core`: 128/128 passed (debug & release).
- Build & image verification (`build-5f765ed36b4a.json.gz`,
  `dist/build-record-rtnetlink-caps-order-20270101.json`, `build.log` in tarball):
  - Candidate image SHA-256: `d060acccdc241277b6c638d0a7efc53057be8e56d48095a2d862bcbece88092e`
- Workspace exercise (`workspace-221c40ebbc22.json.gz`, `workspace.log.gz`,
  `exercise.log` in tarball): 2,615 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-f755c4f3be83.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

- Non-initial network/user namespaces, `RTM_GETLINK` / dump handlers, `rtnetlink_bind`
  mroute group capability checks, and `rtnl_link_get_net_capable` cross-netns target
  checks remain open.
