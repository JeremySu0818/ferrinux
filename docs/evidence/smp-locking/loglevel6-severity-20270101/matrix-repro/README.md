# Unchanged-image focused reproduction

The `flag256` and `flag512` boots were rerun independently on the same image
`1732264b672e580f9d79b3fc29366aa2baa4ed0653b22112f6fd81270f9d5264` with the
same `ferrinux.meminfo` append and Q35 geometry.

Both reproductions produced complete 390-line logs with `Memory:` records at
line 149.
All four focused checks passed with exit 0:

- `flag256`: `check_meminfo` and `check_rcu_window`;
- `flag512`: `check_meminfo` and `check_rcu_window`.

The raw logs, metadata, and comparison outputs are retained here. This
reproduction explains the earlier truncated serial captures as transient; it
does not replace the required fresh full-matrix run or erase the failed attempt.
