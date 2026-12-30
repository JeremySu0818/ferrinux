# NETLINK_NO_ENOBUFS bounded design (scratch)

Upstream: `net/netlink/af_netlink.c:351-371` (`netlink_overrun` and
`netlink_rcv_wake`), `1236-1280` (`netlink_attachskb`), `1417-1434` and
`1451-1586` (broadcast delivery), `1678-1751` and `1754-1828` (option set/get),
`1937-2022` (receive and wake), and `include/uapi/linux/netlink.h:167`
(option 5).

Owner: the bound listener's `NETLINK_S_CONGESTED` state and `sk_err`, plus the
socket's `NETLINK_F_RECV_NO_ENOBUFS` flag. Rust currently has neither the flag
nor congestion state; every fixed-queue overflow writes `pending_error`.

Distinguishing input: bind a group-1 receiver, set option 5 to one, and send
512 valid 1024-byte kernel-uevent requests without receiving between sends.
Predicted reference: option get/set succeeds, overflow drops are counted but
`SO_ERROR` stays zero and receive returns data. Predicted current Rust: option
returns `-ENOPROTOOPT`, overflow returns data only after the pending error is
consumed, and `SO_ERROR` reports 105. A neighboring default-option sequence
predicts 105 on the first overflow, zero after clearing it, zero on another
overflow while congested, and 105 again after draining to an empty receive.

Observed pre-change reference/candidate logs:
`/tmp/opencode/no-enobufs-logs/no-enobufs-reference-before-20261230T215920Z.log`
and
`/tmp/opencode/no-enobufs-logs/no-enobufs-rust-before-20261230T215920Z.log`.
The reference produced the predicted values; Rust produced `-92` for option
operations, `-105` for the first suppressed receive, 105 for the second
suppressed error, and 105 for `CONGESTED_REPEAT` instead of zero. The reference
also produced zero for `TRANSITION_ENABLED` and 105 for
`TRANSITION_DISABLED`.

Scope: implement the pinned flag, first-transition error/congestion rule, and
receive-queue-empty wake for the existing bounded listener queue. Do not claim
exact `sk_rcvbuf`/truesize accounting, general unicast/ACK overflow behavior,
broadcast-send-error returns, blocking waits, or SMP parity.
