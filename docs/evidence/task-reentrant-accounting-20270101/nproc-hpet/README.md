# Matched NPROC differential on the HPET image — 2027-01-01

Job `959bf67ec930` exited 0 because both probe runners completed. This is not
NPROC parity. The raw reference and candidate logs each reach `NPROC:done` and
contain no panic, but their initial geometry differs:

- reference: `RC=0 CUR=7881 MAX=7881 BADRC=-22 NULLRC=-14`
- candidate: `RC=0 CUR=8028 MAX=8028 BADRC=-22 NULLRC=-14`

The result is **DIFF-FAIL for initial NPROC geometry**; `RC`, `BADRC`, and
`NULLRC` match. The candidate image is
`4e34b2d9e60da709fddad2b4463bd6de462bb99c75417db31c76ad1e1f6d2ff5`, the
reference image is `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`,
and both use initramfs
`d4afddfef09b712dee1de5b8502c847d850609326bb13ae94facf4c1bedb5e61`.

Raw logs, metadata, the job receipt, and the exact differential are preserved.
No NPROC value is synthesized or tuned; the geometry gate remains open.
