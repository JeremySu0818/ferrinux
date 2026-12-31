# Exec credential transition — 2026-12-31

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Final inline candidate image: `38fec2f65304286ea2978dbd46b387ae4238105015085b8fe5e6cdb36c6791db`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.

## Implementation

`rust/kernel/task/src/exec.rs` prepares a copied credential, applies the bounded
newc/no-xattr set-ID and no-file-capability commoncap transitions, and saves
`bprm->secureexec` before publication. `PreparedExec::commit` performs
`set_cred_ucounts` and the guarded credential commit. The payload calls this
before ELF setup and `f_initial_stack_aux`, so auxv IDs come from the committed
credential while `AT_SECURE` comes from the saved pre-commit transition.

The prepared credential remains inline. A disposable one-element `Vec<Cred>`
allocation experiment caused a page fault only in the 4096 MiB exec path; it was
reverted. The failed matrix and the superseded allocation candidate are preserved
under `matrix-failed-40a442707ab7/` and `superseded-allocation/`. The inline model
does not cover cred_jar allocation failure at `prepare_creds`; that remains an
open obligation rather than a claimed pass.

The bounded transition includes permitted-set clearing, privileged-root
bounding/inheritable restoration, ambient/effective capability handling,
securebits, initial-namespace ID mapping checks, and saved secureexec. File
capabilities, other LSM hooks, unsafe/ptracer and NO_NEW_PRIVS transitions, mixed
real/effective IDs, real audit contexts, and general VFS exec remain open.

## Live differentials

- `probes/ordinary/`: 20 producer-backed auxv entries match, including
  `AT_SECURE=0`.
- `probes/setuid/`: 20 entries match, including `AT_SECURE=1` and
  `AT_EUID=1000`.
- `probes/setgid/`: 20 entries match, including `AT_SECURE=1` and
  `AT_EGID=1000`.
- `probes/no-group-exec/`: 20 entries match with `AT_SECURE=0`.

Only `AT_RANDOM` and `AT_SYSINFO_EHDR` remain absent; full auxv and stack
randomization parity is not claimed. The raw setuid reference subsequently denies
`iopl(3)` after EUID becomes 1000, faults on `out`, and panics, while the candidate
still exits through isa-debug-exit. This independent syscall/boot mismatch is
tracked in `docs/inventory/obligations/live-syscall-iopl.md`; the auxv DIFF-PASS
does not close it.

## Verification

- Build job `cf0a7e675810` and `xtask verify` pass on the image above. The raw
  build log, build record, verification log, and Rust-input hashes are preserved
  here.
- Workspace job `97212ca70d3c` passed **2,574 tests**, zero failed and zero
  ignored across 417 result groups. The original compressed log and staged-input
  identity are preserved here.
- Probe job `94deaa95a108` passed all four auxv comparisons with the exact
  candidate/reference image identities. Raw logs, metadata, fixtures, and
  reproducers are preserved here.
- Final inline release task tests passed **53 tests** in 13 result groups. Task
  formatting and Clippy pass. Payload Clippy and a disposable `HEAD` baseline
  both exited `0` with 46 warnings; normalized diagnostic multisets match exactly
  (`new_or_increased=[]`, `removed_or_decreased=[]`).
- Q35 matrix job `a68416708d5b` passed **20/20 DIFF-PASS**. `reg256` reached
  the model on attempt 2 after one PIT retry; all other boots, including both
  4096 MiB cases, succeeded on attempt 1. All comparisons, attempts, metadata,
  and raw boots are preserved under `matrix/`.

## Reproducers

`run_differentials.py` runs the four variants using `run_probes.py` and
`compare_norandmaps.py`. Set `EXEC_CREDENTIALS_OUT` to choose a fresh output
directory. The initramfs fixtures and their hashes are under `initramfs/` and
`input.sha256`.

Remaining gates: cred_jar prepare-allocation failure, VDSO, CRNG bytes, nonzero
stack randomization, file capabilities, other LSM transitions, general VFS exec,
the independent `iopl` syscall/boot transition, and the recorded SMP/RCU/IRQ
obligations.
