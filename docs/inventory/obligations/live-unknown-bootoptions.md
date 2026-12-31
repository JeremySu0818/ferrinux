# Unknown boot-option collection — bounded milestone

Status: partially addressed; the active `smp` obligation remains **recheck**.

The pinned `unknown_bootoption`/`print_unknown_bootoptions` path now has a
Rust argv/envp model and a live memblock producer.  Bare unknown options are
collected in argv order, valued options in envp order with the pinned pre-repair
name duplicate rule, and the first notice is emitted before the after-dashes
`set_init_arg` pass.  The name tables are extracted from the pinned defconfig
vmlinux (554 `__param` and 345 `__setup` entries); they do not implement setup
handlers.  The real unknown-string buffer is allocated, formatted, printed with
`KERN_NOTICE`, and freed through `memblock_phys_free`.

Candidate image `2f1582ce602f351d6b5681c581f33efb65bcbb993c8af4b8a6580cb8e9a8aa6f`
passes build/verify, workspace job `9457fe0871c1` (**2,550 passed**, zero failed
and zero ignored), and Q35 matrix job `af198058f495` (**20/20 DIFF-PASS**, all
boots on attempt 1).  Eighteen normal paired probes, including seven quote forms,
match unknown-option messages and successful termination; the `quiet` control separately remains a full-console
DIFF-FAIL because its loglevel suppression is not implemented.  On that earlier
image, three overflow probes matched the exact panic messages but not
termination: reference exits `4`, while the candidate reaches the timeout with
`3` after `halt_forever`; they are message-level passes only.  The live GDB
witness confirms the formatted extent and reserved-count/total release.  The
final bounded overflow-termination follow-up below supersedes that termination
gap only for its tested Q35 System-IO path.

The initial exec-stack follow-up on image
`d52fbea4b767f10ea5030de476dca0e6605828c2bb9db54ae1e20cf1188b2160`
passes workspace job `e5c62d05c89e` (**2,558 passed**, zero failed and zero
ignored) and Q35 matrix job `af1515357a98` (**20/20 DIFF-PASS**, no retries).
The builder now carries collected argv/envp vectors, including non-contiguous
valued options, and `exec_init_file` replaces `argv[0]` with the selected init
filename. Paired default, unknown, after-dashes, duplicate-env, quoted-value,
and `rdinit=/custom` probes match the reference. Complete auxv/filename/
platform/random strings and stack randomization remain outside this bounded
result. Evidence: `docs/evidence/smp-locking/init-stack-argv-envp-20261231/`.

The unknown-string allocation-failure witness on that image also passes:
candidate job `b49be8a9ebaa` and reference job `0477f286e676` both emit
`print_unknown_bootoptions: Failed to allocate 9 bytes` and reach orderly init
completion. `compare.py` records a targeted DIFF-PASS for the diagnostic and
termination, not full-boot parity. Evidence:
`docs/evidence/smp-locking/unknown-bootoptions-alloc-failure-20261231/`.

The `quiet` control was rechecked on the current image
`6804cef59b035cab935ad7def05d3dc291b6c1d583c3137ac17e4618a56c2c2e` against
reference `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.
After CRLF/LF normalization, both logs contain only the init completion records;
see `docs/evidence/smp-locking/quiet-current-20270101/`. The earlier older-image
DIFF-FAIL remains preserved, and full loglevel/debug parity remains open.

The `nofsgsbase` suffix follow-up on image
`03b6c41f362d50c6bd2cdc85269da47a810a1193de981e04e8ab6a240fe3fc30`
passes workspace job `16a412c7839c` (**2,559 passed**, zero failed and zero
ignored) and Q35 matrix job `3b5af81e8003` (**20/20 DIFF-PASS**, no retries).
Paired bare, empty-value, valued, and suffixed-name probes match the reference;
other malformed handlers remain open. Evidence:
`docs/evidence/smp-locking/nofsgsbase-handler-20261231/`.

The ACPI empty-value follow-up on image
`22398c04f81688d7c54bfad111e71e7268914c0ca26a170f274cc36857ae9997`
passes workspace job `fbd9059adfd5` (**2,560 passed**, zero failed and zero
ignored) and Q35 matrix job `3a960265d580` (**20/20 DIFF-PASS**, no retries).
Paired empty-value and nonempty controls match for both handlers. Evidence:
`docs/evidence/smp-locking/acpi-empty-handlers-20261231/`.

The overflow-termination follow-up on final image
`51974e372111dbb855b20e80d345bcbc625d055f0e85b3f4704a52f59ffd46f7`
adds length-gated FADT reset metadata, indexed-FADT selection, signed panic
timeout handling, and a real emergency-restart path. Build/verify, final
workspace job `f145ebf399d7` (**2,565 passed**, zero failed and zero ignored),
release focused tests, lint comparison, ten paired probes, and the live-FADT
GDB control pass. Q35 matrix job `25fc49748491` passed 20/20, and the
indexed-second-FADT control also passed. Full
panic backtrace, non-System-IO/PCI reset-register producers, EFI/BIOS restart,
and `reboot=` mode handling remain open. Evidence:
`docs/evidence/smp-locking/overflow-termination-20261231/`.

The following remain open:

1. Complete initial-stack auxv, filename/platform/random strings, and stack
   randomization; general VFS/rootfs exec and userspace execve remain separate.
2. Other malformed non-early setup-handler return values and complete handler
   integration; the generated tables contain names only. The `nofsgsbase`
   suffix and ACPI empty-value rules are verified separately.
3. Full per-message severity and debug-record parity, including `loglevel=6`;
   see [early loglevel](live-early-loglevel.md) for the replay producer.
4. Full panic backtrace and non-System-IO/EFI/BIOS restart parity, the initial
   NPROC/reservation-geometry DIFF-FAIL, and the other recorded VFS,
   PM/VT8237, registry/`krealloc`, and SMP gates.

Evidence: `docs/evidence/smp-locking/unknown-bootoptions-20261231/`,
`docs/evidence/smp-locking/overflow-termination-20261231/`,
`docs/evidence/smp-locking/init-stack-argv-envp-20261231/`,
`docs/evidence/smp-locking/unknown-bootoptions-alloc-failure-20261231/`,
`docs/evidence/smp-locking/nofsgsbase-handler-20261231/`, and
`docs/evidence/smp-locking/acpi-empty-handlers-20261231/`.
