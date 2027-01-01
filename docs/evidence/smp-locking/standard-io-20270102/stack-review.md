# Boot-stack review for the standard-I/O candidate

The first two standard-I/O images timed out with only SeaBIOS/iPXE output and
no kernel banner or model sentinel. A prior known-good image booted alone with
393 lines and one orderly-shutdown marker, so the stall is candidate-specific.
A 15-second `-d guest_errors` diagnostic produced an empty QEMU debug log and
the same firmware-only serial capture; it is preserved in `guest-errors/`.

Disassembly of the corrected candidate showed a standalone
`mb42f_pnp_resource_window` prologue with five 4 KiB stack probes plus
`0xca8` bytes of additional frame storage, exceeding the pinned 16 KiB boot
stack. The added `pci0_children` census array was moved to
`MB42F_PCI0_CHILDREN` static boot-lifetime storage. This also addresses the
inlining/frame-layout change seen relative to the prior export. The corrected
candidate is being rebuilt; no boot pass is claimed from the earlier images.

A like-for-like archive build of the pre-standard-I/O HEAD showed the same
five 4 KiB probes and `0xca8` frame tail, so the large prologue is pre-existing
and is not a valid root-cause explanation. The static-array experiment was
reverted; it is not part of the candidate repair.
