# Workspace gate after checked VMA arithmetic repair

Job `7af2b7a3fcfc` passed with exit 0. The original compressed log is
`../workspace-gp-final-20270101.log.gz` (SHA256
`6be307d3880158904b6424f6af5039177ecc7e42da2a7c588ee64457e4c401d7`).

The raw log contains 421 result groups: **2,621 passed, 0 failed, 0 ignored**,
and ends with `Exit 0`. Its header binds the same HEAD and reference as the
previous gate and the final staged versions of all three Rust inputs, including
the checked-overflow VMA test. This supersedes the earlier 2,620-test gate for
the changed source; it does not verify the final payload image, which still
needs a rebuild and boot matrix.
