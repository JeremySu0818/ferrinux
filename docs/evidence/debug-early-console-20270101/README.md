# Payload-side debug producer attempt — superseded

Image `8e19fd7955c910ab818a1081eb883921309f2252188251ba25d7504b71197fcd`
passed build/verification but incorrectly emitted `early console in setup code`
through `serial_puts` from `rust_main`. The `-serial file:` control showed an
extra guest-serial record that the pinned default BIOS path does not emit, and
the record was after payload initialization. The raw probes are retained in the
final unit's `raw-attempts/initial-attempts.tar.gz`; this attempt is not a parity
claim.
