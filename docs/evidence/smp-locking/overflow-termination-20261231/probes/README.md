# Overflow and panic-control probes

`results.json` contains ten paired reference/candidate cases on the final image
`51974e372111dbb855b20e80d345bcbc625d055f0e85b3f4704a52f59ffd46f7`.
All ten pass the stated message/termination comparison:

- normal baseline, bare unknown, and after-dashes controls;
- argv, environment, and after-dashes overflow with `panic=-1` (runner `4`,
  QEMU exit `0` on both sides);
- `panic=0` timeout/end-line behavior;
- `panic=1` delay and restart;
- malformed and bare `panic=` diagnostics with the default zero timeout.

This is a targeted differential, not a claim of full boot or full panic-output
parity. The comparison selects the unknown-option, panic, reboot-delay,
parameter-error, and end-of-panic lines; raw logs retain the complete streams.
The reference's panic stack dump and the candidate's missing backtrace producer
remain an explicit open gate. Other boot-log differences and the pre-existing
quiet/loglevel issue are not hidden by this result.
