# x86 IOPL/TSS transition design

## State and ownership

The pinned configuration uses `CONFIG_X86_IOPL_IOPERM=y`. The current task owns
`iopl_emul`; it is initialized to zero and is preserved by the exec identity
update. `kernel_syscall::iopl_transition` validates requested and old levels,
allows same-level and lowering requests without a capability check, and requires
`CAP_SYS_RAWIO` only for raises. Success returns `0` and publishes the new level
through a separate output field. Error returns leave that field at `u32::MAX`.

The payload's `InitSyscallSink` holds the current-task guard only for the
transition. It updates `iopl_emul` before publishing the output level. A denied
request does not change the task or TSS. The existing single-BSP syscall boundary
is the ownership boundary; context migration and SMP TSS sharing remain open.

## TSS and GDT layout

`idt::tss::Tss` starts on a page boundary. Only its 104-byte hardware
header is packed. The naturally aligned extension holds the last sequence
and extent, then the permission arrays at offsets 120 and 8320. Both
arrays include an extra all-ones word. The inclusive limit is 16519.
Level 3 selects the all-zero port bits of `mapall`. Other levels select
the ordinary bitmap if present or an invalid base of 16520.

The original GDT becomes read-only during `mark_readonly`. TSS installation
therefore copies it to `payload_gdt_writable` before installing the descriptor.
The assembly size check and typed copy cover 16 eight-byte entries.
The BSP retains the loaded limit across syscall returns. Early `entry32` retains the original
`gdtr32`; `load_payload_gdt` uses the separate `gdtr32_writable`, and the AP
trampoline retains its original pointer. This avoids both the post-protection
write fault and any pre-initialization GDT change.

## Failure and verification controls

- Invalid requested or old levels return `-EINVAL` without a TSS update.
- An unprivileged raise returns `-EPERM` without changing `iopl_emul`, the TSS,
  or saved RFLAGS.
- Same-level and lowering requests succeed without a new capability check.
- The four-call live probe checks raise, same-level, lowering, invalid level,
  restore, and actual RFLAGS IOPL bits on both kernels.
- The original set-ID auxv probe separately checks the remaining GP/termination
  difference; it is not used to hide that gate.

Shared bitmap ownership, lockdown checks, CLI/STI
fixup, GP signal/panic behavior, and SMP TSS migration remain open obligations.
