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

`HwTss` retains the 104-byte hardware header and adds the pinned bitmap and
`mapall` arrays. The independent host layout probe records:

- fixed header offset: 104;
- `mapall` offset: 8316;
- `mapall` end: 16516;
- inclusive descriptor limit: `0x4083` (16515).

The last byte of each bitmap array is `0xff`, as required for the additional
byte accessed by the CPU. At level 3, `io_map_base` selects `mapall`, whose zero
bits grant all ports. At other levels, the base is `IO_MAPALL_END`, beyond the
inclusive limit, denying all ports in this bounded no-`ioperm` model.

The original GDT becomes read-only during `mark_readonly`. TSS installation
therefore copies it to `payload_gdt_writable` before installing the descriptor.
Runtime updates modify only that copy. Early `entry32` retains the original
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

Full `ioperm` bitmap allocation and sequence handling, lockdown checks, CLI/STI
fixup, GP signal/panic behavior, and SMP TSS migration remain open obligations.
