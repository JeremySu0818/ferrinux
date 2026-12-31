# Workspace gate for the GP register-dump candidate

Job `11ba6d24f1b2` passed with exit 0. The original compressed log is
`../workspace-regs-20270101.log.gz`; the reviewed uncompressed copy is
`raw.log` in this directory. The job record and launcher output are retained
here as well.

The raw log contains 424 result groups: **2,624 passed, 0 failed, 0 ignored**,
and ends with `Exit 0`. All three new `x86-dumpstack` tests passed. The log
header binds base `e82e0a4f576f7604749514f1d6c715e2114649f3`, reference
`d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`, and the seven staged Rust input
entries. A post-run comparison confirmed that the header exactly matches the
current staged raw diff, with no unstaged or untracked Rust, tools, or tests
inputs.

This is a workspace regression result, not a claim of full user-#GP parity or
payload-image verification. The exact differential and Q35 matrix remain
separate evidence records.
