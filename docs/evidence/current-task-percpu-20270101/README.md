# Bounded per-CPU `current_task` milestone — 2027-01-01

## Scope and result

Pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`; base
`74ca4b45183b3b8fcc65680e4c3b31c4c72734d2`.

This unit adds the x86 `.data..percpu` `current_task` pointer and a read-only
task-crate backend. Stable task-slot addresses are resolved without
dereferencing the pointer; actual task access still uses the existing slot
guards. The x86 setup and init producers explicitly publish idle and init
identities. Generic `set_current` metadata transitions do not write per-CPU
state.

This is a bounded storage/read-path increment, not full scheduler, SMP, RCU,
or Ferrinux acceptance.

## Verification

- Debug staged workspace: `workspace-final.log.gz`, **2708 passed, 0 failed**,
  exit 0. Its header records the base, pin, and all three staged Rust blob IDs.
- Release workspace: `workspace-release-final.log` and `.meta`, **2708 passed,
  0 failed across 431 result rows**, exit 0.
- Payload build record: `payload-build-record-final.json`. Image
  `25484606c9a34b346c83a5f415bc9011de9c5c8adf9d67bdb083ae01a0c73e8c`
  passes `xtask verify`.
- Final Q35 matrix job `f911d3836df0`: exit 0, **20/20 DIFF-PASS**, all eight
  boots reached the completion sentinel on attempt 1. Raw logs, comparisons,
  attempts, and metadata are in `matrix-final/`; the launcher log is
  `matrix-final-job.log`. Every metadata file names the image above.
- Matched signal-mask probe on the same image and pinned reference: both reached
  orderly shutdown. `signal-differential.txt` records **39/41 fields matched**.
  The only differences are the already open `kill` producer fields
  `KILL_USR1_RC` (`0` reference, `-38` candidate) and `PEND_AFTER_KILL_OUT`
  (`512` reference, `0` candidate). All signal-mask return/output fields match.
  Raw logs and runner receipts are `signal-reference.log`,
  `signal-candidate.log`, and their `.runner` files. The identical initramfs
  SHA-256 is `f879ad03ca4ea6396683f41dce0a660d352e992e5319d5c5c358207fcf3a9e4b`.
- `cargo fmt --check -p task` and `cargo clippy --locked -p task --all-targets`
  pass. Payload fmt has only the same five pre-existing hunks as the recorded
  baseline (`fmt-payload-final.log`). Direct payload host Clippy retains the
  known `no_std` panic-strategy error (`clippy-payload-final.log`); the real
  cross-target payload build and verify pass.

The base probe in `repro/` records the single-global-selector starting point.
The first draft and its passing but superseded matrix are retained in
`superseded/`; they are not evidence for this revision.

## Remaining gates

`set_current_on_cpu` remains scheduler metadata, not a complete context switch.
Real source/destination `current_task` publication during scheduler switches,
migration, IRQ/RCU interleaving, independent live CPU callers, and hotplug remain
open. The per-CPU backend does not claim concurrent SMP safety from serialized
host tests. NPROC reservation geometry and normal signal producers remain
separate unresolved gates. No NPROC parity or full per-CPU variable-set claim is
made here.
