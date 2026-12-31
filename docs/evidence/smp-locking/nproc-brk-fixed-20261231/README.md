# Fixed brk candidate: failed flag512 matrix

Image `2bc96ff299045f951e9214c21a141ab0eb5e9af5b1f7312f2748d7286f9dd16c`
failed matrix job `2419c9c19cc6` with 18/20 checks passing.  The `flag512`
boot reached the init completion marker but contained only 124 lines and no
`Memory:` line.  Consequently `check_meminfo` and `check_rcu_window` failed;
the other 18 checks passed.  All eight boots are recorded as attempt 1 in
`matrix/attempts.txt`; no PIT retry was used.

An identical-image `flag512` reprobe (`flag512-reprobe.log`) subsequently
produced all 389 lines, including `Memory:` and the init markers.  This is a
reproduction record, not a proof of a harmless flake or of NPROC parity.  The
failed stream and the reprobe are both retained.  The candidate was replaced
by an in-place memblock insertion implementation to remove large early-boot
stack temporaries; a fresh matrix is required for that new image.
