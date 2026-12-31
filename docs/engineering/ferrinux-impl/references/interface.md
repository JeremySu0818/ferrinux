# Test the boundary through its caller

Trace the selected Linux entry, shared checks, dispatch, callback and return
path in order. Mark exceptions and defaults. Identify who owns each check
in Rust and where it can be bypassed. Select the applicable contrasts below
and predict the first difference before running the test.

- **Authority.** Identify the subject, object, governing namespace and time
  of each decision. Where creation and use are separate, vary saved and
  current credentials independently, including both directions of privilege
  change. Check an allowed control and the exact denial and surviving effects.
- **Isolation.** Derive the complete lookup key. Reuse the same local ID in
  two scopes with distinct payloads. Observe lookup, delivery and teardown
  from both sides, then retry within one scope to check collision handling.
- **ABI and error order.** Follow raw arguments through narrowing, sign
  extension, lookup, user copies and writeback. Vary high bits alone. Fail
  two competing checks separately and together. Include a default dispatch
  case and an exception where present. Check errno, bytes and lengths even
  on failure. A write of the original value can still fault.
- **External layouts.** Separate declared length, available backing and
  bytes actually consumed. Vary one bound with the others fixed. Test a
  truncated final field and exact fit. Give neighboring bits distinct values
  to expose incorrect masks, shifts or byte order.

Use a real consumer and an adjacent control. For externally observable
changes run matched probes on the pin and Rust in disposable environments
when feasible. Preserve internal checks separately. If blocked, record the
missing observation and the next probe under [verification](../../verification.md).
