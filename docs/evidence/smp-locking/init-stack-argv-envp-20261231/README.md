# Initial exec-stack argv/envp — bounded milestone

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Candidate image: `d52fbea4b767f10ea5030de476dca0e6605828c2bb9db54ae1e20cf1188b2160`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.

## What changed

`rust/fs/binfmt-elf` now accepts both argv and envp as `StackString` values.
A valued boot option retains its non-contiguous `param` and `value` slices and
is copied as `param=value` without a temporary kernel allocation. The builder
preflights string lengths, embedded NULs, checked size arithmetic, and stack
capacity before writing. It emits `argc`, argv pointers/NULL, envp
pointers/NULL, the existing auxv subset, alignment padding, and strings in the
pinned order. The final pointer-table address is 16-byte aligned.

`exec_init_file` snapshots the collected `F5_INIT_OPTIONS` arrays in C order,
stops at each first NULL, replaces only `argv[0]` with the selected init
filename, and passes both vectors to the builder. The local views do not escape
the stack copy. Empty argv is rejected with `-EINVAL`, as in `kernel_execve`.

## Verification

- Seven focused `elf_cells` tests pass in debug and release. The tests cover
  multiple argv/envp entries, valued options, more than eight arguments, the
  NUL-inclusive 131072-byte string limit, alignment, and failure atomicity.
- `cargo fmt --check -p fs-binfmt-elf` and its Clippy all-targets check are
  clean. The x86_64-unknown-none payload check and image verification pass.
- Workspace job `e5c62d05c89e`: **2,558 passed, zero failed, zero ignored**;
  the raw log and exact staged-input comparison are preserved here.
- Q35 matrix job `af1515357a98`: **20/20 DIFF-PASS**, eight first-attempt
  boots, no retries. The matrix uses the standard initramfs; the paired probe
  below is the argv/envp-specific evidence.

The probe initramfs SHA-256 is
`14a8489020ecda24ed886bd470de6fe90d7451797c9e08744b4ca642eedb5dd5`.
Both sides used Q35, four CPUs, the same append line, and that initramfs.
The distinguishing append was:

```text
console=ttyS0 panic=-1 zz_unknown=value -- after=value
```

Both raw logs contain exactly:

```text
PROBE argc=2 argv=/init argv=after=value env=HOME=/ env=TERM=linux env=zz_unknown=value
```

The raw words also show `argc=2`, two argv pointers and NULL, three envp
pointers and NULL, and an aligned `rsp`. Neighboring paired controls match:

```text
default:   PROBE argc=1 argv=/init env=HOME=/ env=TERM=linux
bare:      PROBE argc=3 argv=/init argv=nokaslr argv=after=value env=HOME=/ env=TERM=linux
duplicate: PROBE argc=2 argv=/init argv=after=value env=HOME=/other env=TERM=linux env=zz_unknown=value
quoted:    PROBE argc=1 argv=/init env=HOME=/ env=TERM=linux env=zz_unknown=value with spaces
```

A second initramfs contains `/init` and `/custom`. With `rdinit=/custom`, both
sides report `PROBE argc=1 argv=/custom env=HOME=/ env=TERM=linux`, proving
that `argv[0]` follows the actual selected filename rather than a constant.
Raw logs and metadata are under `probe/`; the pre-fix logs are under
`probe/before/`.

## Honest absences

This is a bounded argv/envp and pointer-table milestone, not full exec or
initial-stack parity. The crate still has the pre-existing partial auxv model:
it does not produce the complete pinned auxv sequence, the separate filename,
platform, random, or other architecture-specific strings, and it does not
model stack randomization. Full VFS/rootfs exec, userspace execve, allocation
failure injection, overflow termination, NPROC geometry, PM/VT8237 resume,
registry/`krealloc`, and the recorded SMP gates remain open. The probe's
volatile, bounded reads and non-inlined helper are test-only measures against
optimized out-of-bounds reads at the unmapped stack top; they are not kernel
logic.

Evidence: `docs/evidence/smp-locking/init-stack-argv-envp-20261231/`.
