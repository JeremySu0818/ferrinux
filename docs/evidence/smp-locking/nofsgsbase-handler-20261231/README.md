# `nofsgsbase` setup-suffix handler — bounded milestone

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Candidate image: `03b6c41f362d50c6bd2cdc85269da47a810a1193de981e04e8ab6a240fe3fc30`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.

## What changed

`setup_known` now implements the pinned `x86_nofsgsbase_setup` suffix result:
the exact bare setup name succeeds, while any nonempty suffix after the name
returns zero and falls through to `unknown_bootoption`. This covers valued
options, empty values, and suffixed bare names without special-casing one
fixture string. The collected options then use the existing argv/envp initial
stack consumer.

## Verification

- Ten focused `init` unknown-option tests pass in debug and release, including
  bare, valued, empty-value, and suffixed-name cases. `init` Clippy is clean.
- Workspace job `16a412c7839c`: **2,559 passed, zero failed, zero ignored**.
  The raw log and exact two-blob staged-input comparison are preserved.
- Q35 matrix job `3b5af81e8003`: **20/20 DIFF-PASS**, eight first-attempt
  boots, no retries. All raw boots used the candidate image above and exited
  `99` after the completion marker.
- Payload Clippy baseline and candidate each produced 46 normalized warnings;
  there are no new, increased, removed, or decreased diagnostics.

The pre-fix reference/candidate probe with `nofsgsbase=foo` showed the missing
candidate envp entry. After the fix, both sides report:

```text
Unknown kernel command line parameters "nofsgsbase=foo", will be passed to user space.
PROBE argc=1 argv=/init env=HOME=/ env=TERM=linux env=nofsgsbase=foo
```

Paired controls also match:

```text
bare:      PROBE argc=1 argv=/init env=HOME=/ env=TERM=linux
empty:     PROBE argc=1 argv=/init env=HOME=/ env=TERM=linux env=nofsgsbase=
suffixed:  PROBE argc=2 argv=/init argv=nofsgsbasefoo env=HOME=/ env=TERM=linux
```

Raw before/after/control logs, metadata, the probe source and initramfs, build
record, workspace log, matrix logs, and lint JSON are under this directory;
`input.sha256` records the image and probe identities.

## Honest absences

This is a bounded `nofsgsbase` suffix-result milestone, not complete setup
handler integration. Other non-early handlers and their valid side effects and
malformed-input behavior remain open, as do complete initial-stack auxv/stack
randomization, overflow termination, quiet/loglevel parity, NPROC geometry,
and the other recorded VFS/PM/registry/SMP gates.
