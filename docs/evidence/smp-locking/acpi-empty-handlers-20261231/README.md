# ACPI empty-value setup handlers — bounded milestone

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Candidate image: `22398c04f81688d7c54bfad111e71e7268914c0ca26a170f274cc36857ae9997`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.

## What changed

`setup_known` now implements the pinned empty-value result for
`acpi_os_name_setup` and `acpi_enforce_resources_setup`: an empty value returns
zero and falls through to `unknown_bootoption`, while a nonempty value remains
known. The existing argv/envp initial-stack consumer therefore receives the
empty valued options instead of dropping them.

## Verification

- Eleven focused `init` unknown-option tests pass in debug and release,
  including empty and nonempty forms for both handlers. `init` Clippy is clean.
- Workspace job `fbd9059adfd5`: **2,560 passed, zero failed, zero ignored**.
  The raw log and exact two-blob staged-input comparison are preserved.
- Payload Clippy baseline and candidate each produced 46 normalized warnings;
  there are no new, increased, removed, or decreased diagnostics.

The pre-fix `acpi_os_name=` probe showed the missing candidate envp entry. After
the fix, both sides report the unknown notice and:

```text
PROBE argc=1 argv=/init env=HOME=/ env=TERM=linux env=acpi_os_name=
```

The `acpi_enforce_resources=` case matches identically. Both nonempty controls
remain known and produce only `HOME=/` and `TERM=linux`. Raw before/after logs,
metadata, probe source and initramfs, build record, workspace log, and lint JSON
are under this directory; `input.sha256` records the image and probe identities.

## Matrix and remaining gaps

Q35 matrix job `3a960265d580` passed **20/20 DIFF-PASS** with eight
first-attempt boots and no retries. All raw boots used the candidate image and
reached the completion marker with QEMU exit `99`. The receipt and raw comparison
files are in `matrix-job.json`, `matrix-job.log`, and `matrix/`. Other setup
handlers and their valid side effects and malformed-input behavior remain open,
as do complete initial-stack auxv/stack randomization, overflow termination,
quiet/loglevel parity, NPROC geometry, and the other recorded VFS/PM/registry/SMP
gates.
