# Early loglevel counterexample

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Branch and owner

Pinned `do_early_param` dispatches `quiet_kernel`, `debug_kernel`, `loglevel`,
and `ignore_loglevel_setup`.  They update `console_loglevel` or
`ignore_loglevel`; `suppress_message_printing` is evaluated by the console
flush.  The Rust payload previously always passed a fresh default
`LogConsoleCfg` to `printk::console_flush`, so the early options had no live
producer.

The new owner is `F_PRINTK_LOG_CONSOLE_CFG`, copied into each console flush.
`printk::early::scan` computes the state before the first record, and the
`f15_parse_early_options` replay applies each token at the C diagnostic site so
malformed and informational records retain their token-time state and order.

## Distinguishing input and predictions

For `console=ttyS0 panic=-1 quiet`, the reference emits only the initramfs's
own lines.  The old candidate emits the complete kernel log.  A late Boolean
check would leave the banner, command-line echo, and RAM map visible; setting
the real configuration before the first record and using it in the flush should
suppress those records while leaving ring-3 init output untouched.

The neighboring controls are important:

- no early option and `loglevel=7` retain the default console behavior;
- `quiet loglevel=7` restores output, while `loglevel=7 quiet` suppresses it;
- `loglevel=abc` retains the previous state and emits
  `Malformed early option 'loglevel'` at the early-option site;
- `ignore_loglevel` emits `printk: debug: ignoring loglevel setting.` at that
  same site and overrides suppression.

`before/` preserves paired reference/candidate logs for these cases.  The
 probes are message/state observations, not a claim that every pre-existing
per-message severity or debug-record producer is complete.
