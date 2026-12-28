# Local verification delivery and fixture checks

The isolated candidate on 35b9db26 passed 1,936 workspace tests
(`workspace-disk.log.gz`, job c09a773e4b71). The first linked launch
2c478462bb72 selected an incorrect reference directory. The regression
in test_context.py now exercises lookup through a child job. The second
attempt 5827cab3b63c exceeded the tmpfs quota. The incomplete harness log
for 80fe4e2b2210 was empty. Preserve the reference and quota diagnostics
in ref-resolution-before.log.gz and tmpfs-failure.log.gz. The successful
retry used disk-backed TMPDIR and CARGO_TARGET_DIR.

Run `python3 -m unittest discover -s tools/tests`. The final disk-backed
run f043fe682f54 passed 47 tests (tooling.log.gz). Earlier harness passes
covered 45 and 47 tests. The notification cases use local doubles and
disposable linked repositories. No real user session was resumed. A lost
response after enqueue can cause duplicate messages. Review by job ID.

The main working tree already had staged recovery changes. Its debug and
release logs cover 52 tests each across mmap and decompress-gz. The focused
Miri run 8266e423ea10 on that combined input passed
split_right_allocation_failure_preserves_left with leak checks enabled
and 9 other cases filtered. The isolated index digest was
`037fef589ce7cf4c8dda05ab4d90dee41106ccc8035f508e5f72c7851bded92e`.
The job took 271 seconds including setup. Integer-to-pointer warnings still
limit provenance checking. This does not establish a full Miri pass, a
controlled speedup or equivalence of other allocator candidates.

Shell syntax was checked for 27 modified entry points, and all 15 generator
help commands ran from outside the checkout. The E820 generator ran against
the pinned tree with a space in its output path. Full oracle and boot runs
remain separate gates. Historical logs and attribution may name the original
machine. Runtime defaults are documented in
[the job guide](../../engineering/job-delivery.md).

The first linked pre-commit check exposed Git's inherited GIT_DIR overriding
the separate Linux checkout. With the hook environment scoped to this repo,
the final workspace (3a96cd11e9fd, workspace-final.log.gz) passed 1,936
tests. The final harness (9a5dd36b437c, harness-final.log.gz) passed 49
tests including a real linked pre-commit and recovery of a lost worker.
