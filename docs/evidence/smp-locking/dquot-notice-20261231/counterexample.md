# Dquot severity counterexample

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Branch and owner

Pinned `dquot_cache_init` calls `printk(KERN_NOTICE "VFS: Disk quotas %s\n", ...)`. The Rust producer called `record()` with `KERN_INFO`, so the early console configuration suppressed the message at `loglevel=6` even though the pinned notice remains visible.

## Distinguishing input and predictions

For `console=ttyS0 panic=-1 loglevel=6`, the reference predicts a visible `VFS: Disk quotas dquot_6.6.0` record. The old candidate predicted suppression because info level 6 is suppressed when `console_loglevel` is 6. The raw logs in `before/` confirm that difference.

Changing only this producer to the existing `record_notice` path makes the candidate emit the same record. The `loglevel=5` control suppresses it on both sides, and the default control retains it on both sides, ruling out an unconditional-print workaround.

## Evidence boundary

This verifies the dquot producer's severity and its threshold behavior. It does not close full `loglevel=6` parity: other info/notice/warning/debug producers and their records remain open.
