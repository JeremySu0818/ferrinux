# Failed Q35 matrix attempt (preserved)

Job `f39ff4aed47c` failed with exit 1 on image
`1732264b672e580f9d79b3fc29366aa2baa4ed0653b22112f6fd81270f9d5264`.
The matrix reached **16/20**: all eight boots reached the model on attempt 1,
but `check_meminfo` and `check_rcu_window` failed for `flag256` and `flag512`.
Those two serial captures were truncated at the same early boot point and did
not contain the `Memory:` delimiter; each failed flag log has 124 lines. The
complete matrix output, comparisons, attempts, raw QEMU logs, metadata, and job
record are retained here.

This failed attempt is not counted as a passing matrix or hidden by the later
reproduction. The unchanged-image focused reproduction is in `../matrix-repro/`.
