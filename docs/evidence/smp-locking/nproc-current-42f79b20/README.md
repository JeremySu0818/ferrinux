# NPROC differential on committed standard-I/O image — 2027-01-02

The preserved probe archive `d4afddfef09b712dee1de5b8502c847d850609326bb13ae94facf4c1bedb5e61`
was run on both the committed candidate image `a2bdbd6f…` and the pinned
reference image `eed554fa…` with Q35, `qemu64`, 2048 MiB, four CPUs, and
`console=ttyS0 panic=-1 nokaslr`.

- Candidate job `6a3b8854c712`: `RC=0`, `CUR=MAX=8028`, `BADRC=-22`,
  `NULLRC=-14`, one `NPROC:done`, no panic.
- Reference job `39d3e738833d`: `RC=0`, `CUR=MAX=7881`, `BADRC=-22`,
  `NULLRC=-14`, one `NPROC:done`, no panic.

The initial geometry remains **DIFF-FAIL**. Matching syscall error results do
not establish reservation parity. No NPROC value, reservation, or reference
geometry was synthesized or tuned. Raw logs, metadata, job receipts, input
hashes, and the exact differential are retained here. The next step is a
caller-driven reservation/per-CPU geometry investigation, not a value override.
The follow-up GDB captures and exact region comparison are in `geometry/README.md`;
they confirm matching memory regions but different reserved producers and extents.
