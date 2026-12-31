# Unknown-string allocation-failure witness

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Candidate image: `d52fbea4b767f10ea5030de476dca0e6605828c2bb9db54ae1e20cf1188b2160`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.
Both runs used Q35, four CPUs, `console=ttyS0 panic=-1 nokaslr`, and initramfs
SHA-256 `702d69425edcd9e55473dfc6758a6dd64662b593cd3a8cba32759676d994a5b3`.

## Result

The existing Rust `address == 0` branch and the pinned reference branch both
produce the same targeted diagnostic and then reach orderly init completion:

```text
print_unknown_bootoptions: Failed to allocate 9 bytes
FERRINUX-INIT: done, requesting orderly shutdown
```

`compare.py` verifies the normalized failure line, absence of the normal
unknown-options notice, completion marker, QEMU exit `99`, and passing job
receipts. `comparison.json` records **DIFF-PASS for this failure diagnostic and
termination only**. It does not claim full-boot byte parity.

## Valid injection points

- Candidate job `b49be8a9ebaa`: at the real `FreeRangesRev::next` call at
  `0x105ce56`, with `rdi == rsp+0x26380` and `rsi == rsp+0x153d0` guards. The
  iterator's zero `Option` discriminant makes `find_range_top_down` return no
  range and `alloc_range` return zero. The following instruction is resumed
  without changing `%rsp`.
- Reference job `0477f286e676`: at the pinned `start_kernel` call to
  `memblock_alloc_try_nid` at `0xffffffff835ccdad`, guarded by `len == 9`.
  Returning zero reaches the reference `_printk` failure branch.

The normal control in `trace2/` reaches the ordinary unknown-options notice and
completion. The valid candidate and reference failure logs are in `candidate/`
and `reference/`; their raw GDB scripts and logs are preserved beside them.

## Discarded and exploratory attempts

`watch/` and `trace/` are intentional-kill call-site discovery witnesses, not
passing boots. `invalid-wrong-pc/` records a discarded attempt that used the
argument-setup instruction instead of the call instruction and timed out; it is
not evidence for the result. These attempts are retained to preserve the
failure-recovery trail. No production source change was needed for this bounded
failure-path verification.

Malformed setup handlers, overflow termination, complete auxv/stack
randomization, quiet/loglevel parity, NPROC geometry, and the other recorded
VFS/PM/registry/SMP gates remain open.
