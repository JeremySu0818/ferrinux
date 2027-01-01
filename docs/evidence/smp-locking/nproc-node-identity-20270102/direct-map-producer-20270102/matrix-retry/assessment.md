# flag256 matrix retry assessment

The first full matrix job `537110ab9cc9` exited 1 with 18/20 checks passing.
Its `flag256` serial log stopped after `..TIMER` and lacked the later `Memory:`
and `Run /init` lines; `check_meminfo` and `check_rcu_window` correctly rejected
that truncated capture. The failed matrix, raw attempts, comparisons, and job
receipt are preserved in `../matrix-failed/`.

A GDB-controlled boot of the same image and inputs contained the complete
window. A subsequent exact flag256 boot without GDB also completed with
`Memory:` and `Run /init`; `check_meminfo` and `check_rcu_window` both return
DIFF-PASS. Those raw logs and comparisons are in this directory. This supports
a transient serial-capture loss, not a production producer failure. The full
matrix is being rerun with a new label; the failed attempt is not counted as a
pass and no gate is weakened.
