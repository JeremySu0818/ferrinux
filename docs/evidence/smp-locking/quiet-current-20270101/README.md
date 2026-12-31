# Quiet console differential — 2027-01-01

The current candidate image `6804cef59b035cab935ad7def05d3dc291b6c1d583c3137ac17e4618a56c2c2e`
and pinned reference image `eed554fa034c71e6d6e932553676182fc4643ba3916d83d84e487cfc1094e78d`
were booted with `console=ttyS0 panic=-1 quiet` on Q35 with the same initramfs.
Both reached `FERRINUX-INIT: done, requesting orderly shutdown`.

The earlier saved `quiet-control` mismatch was from an older candidate image and
does not reproduce on the current image. The fresh raw logs and metadata are in
this directory. After normalizing CRLF to LF, the logs are byte-identical and
contain only the init completion records; no kernel console records are emitted.
See `comparison.txt` for the exact comparison and the retained line-ending
difference. This closes the specific quiet-suppression observation, not the
broader loglevel/debug or full-boot parity gates.
