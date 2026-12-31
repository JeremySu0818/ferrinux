# x86 `ioperm` transition design

## Bounded scope and ownership

The bounded producer is the current task's unshared I/O permission bitmap. The
first enabling `ioperm` allocates a full 1,024-word bitmap with every permission
bit set. A disable request with no bitmap returns `0` without allocating. The
owner is `Task::io_bitmap`; the hardware TSS receives a copy at the syscall
boundary. Fork/bitmap sharing, lockdown, and SMP TSS migration are not claimed.
A refcount other than one fails closed instead of creating an alias.

## Ordered transition

1. Validate `(from + num <= from) || (from + num > 65536)`, including overflow
   and zero-length requests, before allocation or permission checks.
2. For `turn_on != 0`, require `CAP_SYS_RAWIO` from the current credential.
   Lockdown remains a separate producer obligation.
3. Allocate the 16-byte header and words in a single 8,208-byte object.
   Initialize in place to fit the syscall stack. Allocation failure returns
   `-ENOMEM` without changing the old bitmap or TSS.
4. Clear bits for `turn_on != 0`, set them for `turn_on == 0`, recompute the
   dirty byte count, and advance the global sequence only when the bitmap
   remains active. The range is validated before allocation; any later error is
   an invariant violation and fails closed rather than returning after a partial
   update. If every permission is denied, release the owner and invalidate the
   TSS base instead of advancing the sequence.
5. Release the task guard before publishing. `iopl_emul == 3` selects `mapall`;
   otherwise an active bitmap supplies the per-task bitmap and no bitmap
   invalidates the base. Neither case erases the previous copy extent.
   On a sequence change copy the larger of the old and current dirty
   prefixes before replacing the metadata. Saved user RFLAGS are unchanged.

## Failure and verification controls

- Zero length, overflow, and out-of-range requests return `-EINVAL` before any
  allocation or state change.
- An unprivileged enable returns `-EPERM`; a disable with no bitmap returns `0`.
- Allocation failure leaves the previous owner and TSS intact, and a later
  retry can allocate and publish successfully.
- Range tests cover bit 0 and bit 65,535, max-byte recomputation, sequence
  growth, and reboot ownership reset.
- Prior probe job `88e337b80138` passed the live ordinary and set-ID checks on
  attempt 1 for every boot on image `bda4befb…`, including enable/disable/
  re-enable, last-port handling, unprivileged `-EPERM`, no-bitmap disable, and
  an `out 0x501` driven by the per-task bitmap. The final range-failure-atomic
  differential is recorded separately. The pinned selftests additionally require unprivileged disable
  of an existing bitmap and fork/unshare parent and child independence; those
  transitions and lockdown, GP termination, and SMP behavior remain open.
