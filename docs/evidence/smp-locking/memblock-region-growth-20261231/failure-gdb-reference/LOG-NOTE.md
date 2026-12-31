# Reference failure-log limitation

Job `a9681c9770dc` is the valid failure-branch state witness: it injected the
reserved-array/one-byte/128-entry condition, reached the actual allocation
failure branch, and preserved `cnt=128`, `max=128`, the original `total_size`,
and the original inline `regions` pointer.

Job `10c23bc0e3da` was a separate attempt to capture the serial diagnostic
without killing the producer. QEMU exited before any kernel serial output was
captured; its raw log contains only firmware text. It is **not** a reference
failure differential and is not used to claim matching diagnostics. The
candidate log job `64d45ca94c91` did capture both the resize error and the
blacklist allocation failure. Keep the reference serial-diagnostic gate open.
