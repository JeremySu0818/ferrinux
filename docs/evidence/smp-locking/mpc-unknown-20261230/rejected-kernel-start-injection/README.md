# Rejected unknown-MPC probe: monitor stop raced the late walk

Job `3be449fff866` exited 0 and verified the modified table, but `dump_seen`
was false. Stopping at the initial `Linux version` line still did not prevent
the original late walk from completing before the monitor took effect. Raw
output, reference log, probe result, and memory images are preserved here.

The next probe uses a breakpoint at `mpparse_get_smp_config` and dumps the
modified table from GDB before resuming, eliminating that timing race.
