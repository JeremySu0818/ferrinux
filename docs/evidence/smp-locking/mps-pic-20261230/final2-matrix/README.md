# Final2 matrix capture note

Job `4289265ab884` reported 20/20 comparisons, but the `reg-256` raw log was
truncated after `..TIMER` and contained only the three userspace init lines.
The original QEMU log has the same 8,621-byte truncation; this was preserved
rather than normalized.  A fresh diagnostic boot `93f783b12319` on the same
image `abd8dcaf…` produced a complete 390-line log with the normal
`Run /init as init process` tail and one completion marker.  The truncation is
therefore a transient serial-capture artifact, not a deterministic boot
failure.  The replacement full matrix is in `../final3-matrix/` and contains
complete raw logs for all eight boots.
