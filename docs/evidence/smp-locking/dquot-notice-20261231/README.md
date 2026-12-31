# Dquot `KERN_NOTICE` severity — bounded milestone

Reference pin: `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.
Candidate image: `9110a6b6b7978f791eb040bac5e0a2731e8b1024ac057e17f595632068cac21b`.
Reference image: `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`.

## What changed

Pinned `dquot_cache_init` emits `VFS: Disk quotas %s` with `KERN_NOTICE`.
The Rust producer at `rust/arch/x86/kernel/kernel-x86-64/src/main.rs` called
the generic `record()` path (`KERN_INFO`) instead. It now calls the existing
`record_notice` path, preserving the pinned severity without changing message
content or ordering.

## Verification

- With `console=ttyS0 panic=-1 loglevel=6`, the reference retains the dquot
  notice while the old candidate suppressed it. After the change, both sides
  emit `VFS: Disk quotas dquot_6.6.0` and reach orderly init completion.
- The `loglevel=5` control suppresses the dquot notice on both sides; the
  default-loglevel control retains it on both sides.
- Workspace job `fdaa3c432078`: **2,560 passed, zero failed, zero ignored**.
  The raw log and exact one-blob staged-input comparison are preserved.
- Payload Clippy baseline and candidate each produced 46 normalized warnings;
  there are no new, increased, removed, or decreased diagnostics.

Raw before/after logs, threshold controls, build record, workspace log, and
lint JSON are under this directory; `input.sha256` records the image and
initramfs identities.

## Matrix and remaining gaps

Q35 matrix job `2d2be4465838` passed **20/20 DIFF-PASS** with eight
first-attempt boots and no retries. All raw boots used the candidate image and
reached the completion marker with QEMU exit `99`. The receipt and raw comparison
files are in `matrix-job.json`, `matrix-job.log`, and `matrix/`. This does **not**
close full `loglevel=6` parity: other per-message severity and debug-record
producers remain open, along with other setup handlers, complete initial-stack
auxv/stack randomization, overflow termination, NPROC geometry, and the recorded
VFS/PM/registry/SMP gates.
