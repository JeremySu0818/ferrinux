# Focused HPET snapshot boots — 2027-01-01

Image `4e34b2d9e60da709fddad2b4463bd6de462bb99c75417db31c76ad1e1f6d2ff5`
passes `xtask verify` (`../verify-hpet.log`). Four independent 512 MiB flag
boots on this image, including the initial focused control and three repeats,
each produced a 391-line raw log with `Run /init` and the init completion
sentinel, and no `FERRINUX-MB5A: PANIC` record. Every `.meta` file records the
same image hash.

These boots validate the IRQ-consistent endstate snapshot on the live caller;
they do not replace the full Q35 matrix or the NPROC differential.
