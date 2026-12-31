# Initial-stack argv/envp counterexample

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## Branch and owner

Pinned `kernel_execve` counts the kernel argv/envp arrays, copies the filename,
then copies envp and argv strings backwards. `create_elf_tables` writes `argc`,
argv pointers and NULL, envp pointers and NULL, and auxv; `STACK_ROUND` aligns
the resulting pointer-table address. `run_init_process` replaces
`argv_init[0]` with the actual init filename.

The old Rust builder accepted only one argv slice, had an eight-pointer/fixed
128-byte temporary representation, and emitted separate `argv_ptr`/`envp_ptr`
fields instead of the C pointer arrays. Consequently the collected unknown
options and after-dashes arguments had no live userspace consumer.

## Distinguishing input and predictions

For `console=ttyS0 panic=-1 zz_unknown=value -- after=value`, the pinned parser
puts `zz_unknown=value` in envp and `after=value` in argv. The reference probe
therefore predicts `argc=2`, `/init`, `after=value`, `HOME=/`, `TERM=linux`, and
`zz_unknown=value`. A builder that drops envp or special-cases only the unknown
notice cannot produce that userspace observation.

The pre-fix candidate log under `probe/before/` instead has `argc=1` and invalid
pointer data. The fixed candidate and the reference both produce:

```text
PROBE argc=2 argv=/init argv=after=value env=HOME=/ env=TERM=linux env=zz_unknown=value
```

The raw candidate words are `2, /init-ptr, after=value-ptr, 0, HOME-ptr,
TERM-ptr, zz_unknown-ptr, 0`; the reference has the same relative vector shape.
The candidate `rsp` is 16-byte aligned, as is the reference `rsp`.

## Neighboring controls and failure cases

The paired default, bare-argv, duplicate-env, and quoted-value controls are in
`probe/`; all match. A two-file initramfs with `rdinit=/custom` also matches
with `argv[0]=/custom`, ruling out a hard-coded `/init` replacement.

Host regressions cover embedded NUL rejection, the exact NUL-inclusive string
limit, more than eight arguments, and tiny-stack failure. The tiny-stack and
over-limit cases leave the input buffer unchanged because preflight fails
before publication. Live unknown-string allocation-failure injection and
overflow termination remain separate open gates; this milestone does not claim
those paths.

## Evidence boundary

The paired probe establishes userspace argv/envp content and vector shape for
the listed inputs. It does not establish complete auxv contents, filename/
platform/random strings, stack randomization, general VFS exec, or full exec
failure parity. Those remain explicitly open.
