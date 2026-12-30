# Rejected unknown-MPC probe: GDB thread/register diagnostic

Job `5ee5030d32a1` failed with exit 1. Thread selection and register reads
worked (`qfThreadInfo`, `g`, `Hg0`, `Hc0`), but all memory reads still returned
`E14` and the memory-map response was empty. No write or dump was observed.
Raw output and the reference log are preserved here.

This rules out thread selection as the sole explanation; the next probe uses
the native GDB client and a reset-state smoke test to validate the transport
and addressing independently.
