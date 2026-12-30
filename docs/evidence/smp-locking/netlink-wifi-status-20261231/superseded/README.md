# Superseded probe attempt

The first WiFi-status probe transformation changed the option name but left its
numeric value at 40. Its reference and Rust transcripts therefore matched because
they exercised the already implemented `SO_RXQ_OVFL` option, not WiFi status.
Those logs, the reconstructed option-40 probe, and its initramfs are retained here
only to document the invalid experiment. They are not evidence for option 41.
The valid option-41 probe and its baseline are under `before/`.
