# Superseded workspace launch: reused log path

Job `5f6dc8b014e7` exited 1 before running the workspace tests. Its raw job log
contains only `Use a fresh workspace log path`; there is no new test result or
exit marker. The requested output path already contained the older pre-comment
workspace receipt, preserved here as `reused-old-workspace.log.gz`.

The old receipt has 2,371 passing tests and object ID
`8760b5c6619c284af131fcbe695aebc955faae29` for `main.rs`. The corrected staged
inputs in `current-inputs.txt` use object ID
`abba2a1cd8d9e8ba26f6ac399d9edc9cd762c726`. This was a workflow rejection, not
a test failure and not evidence for either source snapshot. A fresh output path
is required for the corrected workspace run.
