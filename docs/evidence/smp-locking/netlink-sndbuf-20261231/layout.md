# `SO_SNDBUF` layout and sysctl boundary — 2026-12-31

The reference pin is `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
The layout oracle is `btf-20261218T135138Z/vmlinux`; its `.config` differs from
the reference `defconfig-20261217T021654Z/.config` only in debug-info/pahole/GDB
settings (12 changed lines, no non-debug configuration changes).

`pahole -C sk_buff` and `pahole -C skb_shared_info` report sizes 232 and 320.
The reference x86 config has `CONFIG_X86_L1_CACHE_SHIFT=6`, so
`SKB_DATA_ALIGN` rounds to 64 bytes. Therefore:

- `ALIGN(sizeof(struct sk_buff), 64) = 256`;
- `ALIGN(sizeof(struct skb_shared_info), 64) = 320`;
- `TCP_SKB_MIN_TRUESIZE = 2048 + 256 = 2304`;
- `SOCK_MIN_SNDBUF = 2 * 2304 = 4608`;
- `SKB_TRUESIZE(256) = 256 + 256 + 320 = 832`, and the existing default
  `832 * 256 = 212992` agrees with `sysctl_wmem_default`.

Pinned `sysctl_wmem_max` starts at `4 << 20 = 4194304`. `SO_SNDBUF` first applies
the C `u32` input conversion/clamp, then the signed `INT_MAX/2` clamp, doubling,
and the 4608 minimum. The implementation covers that initial sysctl state. No
live netns sysctl producer exists in the current Rust tree, so mutation of
`wmem_max`/`wmem_default` through procfs remains an open prerequisite; this
record does not claim runtime sysctl parity.
