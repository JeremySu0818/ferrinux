# Lock-free matrix with a truncated raw boot capture — 2027-01-01

Job `be65d4bb0a97` exited 0 and its 20 comparison reports say `DIFF-PASS`,
but this is not accepted as a clean payload gate. In the raw
`logs/reg-2048.log`, the last kernel record is `..TIMER` at `0.177909`;
the next records are the three initramfs lines, with no `Memory:`, SMP,
initramfs-unpacking, or `Run /init` records. The other seven raw boots contain
the expected full boot sequence and completion sentinel.

The pinned Linux golden for this configuration contains the full sequence.
The candidate image and command line are the ones recorded in the matrix
metadata. The distinguishing input is therefore the regular 2048 MiB boot
(`console=ttyS0 panic=-1`) versus the complete flag/control boots and the
fresh diagnostic boot on the same image. The owner of the missing console
records is unresolved: this evidence does not establish whether the cause was
an intermittent capture/console failure or a payload defect.

A fresh diagnostic boot with the identical image, initramfs, memory, SMP and
append line produced a complete 390-line log ending in the init sentinel
(`diagnostic-reg2048.log` and `.meta`). That control does not erase or retry
away the anomalous matrix capture.

Verified identity for the anomalous run:

- image SHA-256 `7fd6c9be1c5240b9b3eb78ad4712b32599b4dfedd6e401b4ea515f339b749736`
  in all eight matrix metadata files and the current image/build record;
- all 11 staged Rust blob IDs in `workspace-lockfree.log.gz` match the current
  index, with no unstaged Rust changes;
- 20/20 comparison reports and all eight completion sentinels were present,
  but the raw `reg-2048` completeness check above remains open.

A fresh matrix job `7d2b139a4e7f` was launched to check the same image. Its
result must be inspected independently; this directory preserves the earlier
job and raw evidence without acknowledging it as a pass.
