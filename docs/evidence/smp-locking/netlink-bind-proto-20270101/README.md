# Netlink Protocol Table Isolation, `RTNLGRP_MAX`, and `rtnetlink_bind` Capability Fix (`netlink-bind-proto-20270101`)

## Upstream Contract (Pinned Linux `v7.3.9` @ `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`)

- `net/netlink/af_netlink.c:989-1080` (`netlink_bind`) & `1680-1725` (`netlink_setsockopt`) & `1774-1792` (`netlink_getsockopt` `NETLINK_LIST_MEMBERSHIPS`) & `2123-2136` (`__netlink_change_ngroups`):
  1. Each netlink protocol owns an independent `nl_table[protocol]` portid hash table
     and multicast listener list (`NETLINK_ROUTE` vs `NETLINK_KOBJECT_UEVENT` portids
     and broadcasts/unicasts never collide or cross protocols).
  2. `rtnetlink_net_init` (`net/core/rtnetlink.c:7218-7229`) sets `.groups = RTNLGRP_MAX`
     (`39`, `include/uapi/linux/rtnetlink.h:819`) and `.bind = rtnetlink_bind`, whereas
     `uevent_net_init` (`lib/kobject_uevent.c:776-780`) creates 32 groups with no `.bind` hook.
  3. `rtnetlink_bind` (`net/core/rtnetlink.c:7171-7181`) requires `CAP_NET_ADMIN` in
     `net->user_ns` for `RTNLGRP_IPV4_MROUTE_R` (`30`, bit `29`) and
     `RTNLGRP_IPV6_MROUTE_R` (`31`, bit `30`) on `bind()` (after `netlink_realloc_groups`
     and bound portid validation, before insertion) and `NETLINK_ADD_MEMBERSHIP`
     (not `NETLINK_DROP_MEMBERSHIP`).
  4. `netlink_bind` replaces only the low 32 bits of `nlk->groups[0]`, preserving
     high group bits (`33..=39`) set via `NETLINK_ADD_MEMBERSHIP`, and
     `NETLINK_LIST_MEMBERSHIPS` reports `ALIGN(BITS_TO_BYTES(ngroups), 4)` (`8` bytes
     for `NETLINK_ROUTE`, `4` bytes for `NETLINK_KOBJECT_UEVENT`).

## Defects Fixed

1. **Cross-protocol portid collision and cross-protocol packet injection**: `user_bind`,
   `user_broadcast`, `uevent_broadcast`, `uevent_unicast`, `netlink_ack`, and receive/close
   helpers matched listeners by `portid` alone without `protocol`. A `NETLINK_ROUTE` socket
   could not bind a portid already used by `NETLINK_KOBJECT_UEVENT` (`-EADDRINUSE`),
   `NETLINK_ROUTE` unicasts injected packets directly into a `NETLINK_KOBJECT_UEVENT` socket,
   and kobject uevent broadcasts delivered to `NETLINK_ROUTE` sockets bound to group 1.
2. **Missing `rtnetlink_bind` `CAP_NET_ADMIN` enforcement (privilege bypass)**: unprivileged
   users could subscribe to `RTNLGRP_IPV4_MROUTE_R` (`30`) and `RTNLGRP_IPV6_MROUTE_R` (`31`)
   via `bind()` and `NETLINK_ADD_MEMBERSHIP`, returning `0` instead of `-EPERM`.
3. **Truncated `NETLINK_ROUTE` group bitmap**: `NETLINK_ROUTE` used 32 groups instead of
   `RTNLGRP_MAX = 39`, rejecting groups `33..=39` with `-EINVAL` and reporting 4-byte
   `NETLINK_LIST_MEMBERSHIPS` instead of 8 bytes.

## Verification Evidence

- Base HEAD: `a272c75efe5b89ef7d7dc663ba621d20cd75c98f`
- Live differential probe (`NLB=`, same no-SSE `/init` ELF on pinned Linux `v7.3.9`
  `bzImage` vs Ferrinux via `tools/qemu/run_kernel.sh` on pinned QEMU 11.1.4;
  archived in `live-diff.tar.gz`):
  - Reference Linux:
    `NLB=0,0,-98,-111,0,-22,1,0,1,-22,0,-1,1,-1,-1,-1,0,0,-22,0`
  - Before (`a272c75e`):
    `NLB=0,-98,-98,5,-22,-22,-4,0,-4,-22,0,0,-4,-22,0,0,0,-22,-22,0`
    (11/20 divergences: cross-protocol collision, cross-protocol unicast injection `5`,
    group-39 `-EINVAL`, 4-byte list, and unprivileged mroute `bind`/`ADD_MEMBERSHIP` returning `0`.)
  - After (candidate image `44713077714a3bb77dc4a1d18554f5c7ad766d1c9e314f4038c967f05cba04b2`):
    `NLB=0,0,-98,-111,0,-22,1,0,1,-22,0,-1,1,-1,-1,-1,0,0,-22,0` (20/20 exact match).
- Red unit reproduction (`red.log` in `build-and-unit-logs.tar.gz`):
  `rtnetlink_bind_isolates_protocol_and_enforces_mroute_caps_and_rtnlgrp_max` failed
  before the fix (`left: Err(-98), right: Ok(())`).
- Green crate checks (`clippy.log`, `test-debug.log`, `test-release.log` in tarball):
  - `rustfmt --check` on all 6 touched files
  - `cargo clippy --manifest-path rust/Cargo.toml --locked -p net-core --tests -- -D warnings`
  - `cargo test --manifest-path rust/Cargo.toml --locked -p net-core`: 129/129 passed (debug & release).
- Build & image verification (`build-0e9f54a48dfa.json.gz`,
  `dist/build-record-netlink-bind-proto-20270101.json`, `build.log` in tarball):
  - Candidate image SHA-256: `44713077714a3bb77dc4a1d18554f5c7ad766d1c9e314f4038c967f05cba04b2`
- Workspace exercise (`workspace-c34e33421d06.json.gz`, `workspace.log.gz`,
  `exercise.log` in tarball): 2,617 passed, 0 failed, 0 ignored.
- Q35 boot matrix (`matrix-48f0fac02dbf.json.gz`, `matrix.tar.gz`,
  `matrix.log.gz`) on pinned QEMU 11.1.4: 20/20 passed on attempt 1 (no retries).

## Remaining Gaps

- Non-initial network/user namespaces, `rtnetlink` multicast event generation on link
  changes, additional netlink protocols beyond `NETLINK_ROUTE` and `NETLINK_KOBJECT_UEVENT`,
  and dynamic listener/socket storage beyond bounded slots remain open.
