# Workspace verification notes

- Job `8f8279c06e23` failed in `dynamic_chunk_initializes_real_bitmap_and_metadata`
  with a stale-looking trailing `populated` value.  The raw failed log is retained
  as `workspace-debug-final2-failed.log.gz` and the original as
  `workspace-debug-final2.log.gz`.  The staged-input snapshot matched exactly.
- The focused test and 20 repeated isolated runs passed, as did the final debug
  and release workspace suites.  A C layout probe confirmed the Rust flexible-array
  offsets and `struct_size` against the pinned layout.  No production allocator
  change was made on speculation; the experimental test poison was reverted.
- This is a preserved historical failure, not proof that every possible parallel
  schedule is safe.  The final suites are the current verification evidence.
- Earlier candidate failures (`B-F11B-PM` and the single-family `f11b … 1110`
  gate) are retained in `candidate/` and `controls/`.  The PM-aware and mixed-entry
  candidates subsequently passed their live controls.
